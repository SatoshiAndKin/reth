//! Bounded RPC input for `eth_simulateV1`.

use alloy_rpc_types_eth::{
    simulate::{SimulatePayload, SimulatePayloadLimitExceeded, SimulatePayloadSeed},
    TransactionRequest,
};
use jsonrpsee_types::request_codec::{self, RawValue};
use reth_rpc_eth_types::{simulate::EthSimulateError, EthApiError};
use serde::{
    de::{DeserializeOwned, DeserializeSeed},
    Deserialize, Deserializer, Serialize,
};

/// Maximum number of calls accepted in one `eth_simulateV1` request.
const MAX_SIMULATE_CALLS: usize = 4096;

/// An `eth_simulateV1` payload decoded after the server knows its allocation limits.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum RawSimulatePayload<TxReq = TransactionRequest> {
    /// JSON captured by the active RPC codec.
    Raw(Box<RawValue>),
    /// A payload supplied by an in-process caller.
    Parsed(SimulatePayload<TxReq>),
}

impl<TxReq> From<SimulatePayload<TxReq>> for RawSimulatePayload<TxReq> {
    fn from(payload: SimulatePayload<TxReq>) -> Self {
        Self::Parsed(payload)
    }
}

impl<'de, TxReq> Deserialize<'de> for RawSimulatePayload<TxReq> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Box::<RawValue>::deserialize(deserializer).map(Self::Raw)
    }
}

impl<TxReq: DeserializeOwned> RawSimulatePayload<TxReq> {
    /// Decodes the payload under the supplied block limit and the RPC call limit.
    ///
    /// Excess blocks take precedence over excess calls. Invalid JSON or excess calls return
    /// invalid params.
    pub fn parse(self, max_blocks: usize) -> Result<SimulatePayload<TxReq>, EthApiError> {
        let payload = match self {
            Self::Raw(raw) => {
                let mut decoder = request_codec::Deserializer::from_str(raw.get());
                let result = SimulatePayloadSeed::new(max_blocks, MAX_SIMULATE_CALLS)
                    .deserialize(&mut decoder)
                    .map_err(invalid_params)?;
                decoder.end().map_err(invalid_params)?;
                result
            }
            Self::Parsed(payload) => {
                if payload.block_state_calls.len() > max_blocks {
                    Err(SimulatePayloadLimitExceeded::Blocks)
                } else {
                    let calls = payload
                        .block_state_calls
                        .iter()
                        .fold(0usize, |calls, block| calls.saturating_add(block.calls.len()));
                    if calls > MAX_SIMULATE_CALLS {
                        Err(SimulatePayloadLimitExceeded::Calls)
                    } else {
                        Ok(payload)
                    }
                }
            }
        };
        payload.map_err(|err| match err {
            SimulatePayloadLimitExceeded::Blocks => {
                EthApiError::other(EthSimulateError::TooManyBlocks)
            }
            err => EthApiError::InvalidParams(err.to_string()),
        })
    }
}

fn invalid_params(error: request_codec::Error) -> EthApiError {
    EthApiError::InvalidParams(request_codec::decode_error_message(error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonrpsee_types::{error::ErrorObjectOwned, Params};

    fn payload_with_calls(counts: &[usize]) -> String {
        let blocks = counts
            .iter()
            .map(|&count| format!(r#"{{"calls":[{}]}}"#, vec!["{}"; count].join(",")))
            .collect::<Vec<_>>()
            .join(",");
        format!(r#"{{"blockStateCalls":[{blocks}]}}"#)
    }

    fn parse(
        input: &str,
        max_blocks: usize,
    ) -> Result<SimulatePayload<TransactionRequest>, EthApiError> {
        let input = format!("[{input}]");
        Params::new(Some(&input)).sequence().next::<RawSimulatePayload>().unwrap().parse(max_blocks)
    }

    #[test]
    fn uses_configured_block_limit() {
        let input = payload_with_calls(&vec![0; 1025]);
        assert_eq!(parse(&input, 1025).unwrap().block_state_calls.len(), 1025);
        let err: ErrorObjectOwned = parse(&input, 1024).unwrap_err().into();
        assert_eq!(err.code(), -38026);
    }

    #[test]
    fn bounds_calls_across_blocks() {
        let input = payload_with_calls(&[MAX_SIMULATE_CALLS - 1, 2]);
        let err: ErrorObjectOwned = parse(&input, 2).unwrap_err().into();
        assert_eq!(err.code(), -32602);
    }

    #[test]
    fn accepts_call_limit() {
        let input = payload_with_calls(&[MAX_SIMULATE_CALLS]);
        assert_eq!(parse(&input, 1).unwrap().block_state_calls[0].calls.len(), MAX_SIMULATE_CALLS);
    }

    #[test]
    fn checks_limits_for_a_parsed_payload() {
        let input = payload_with_calls(&[MAX_SIMULATE_CALLS, 1]);
        let parsed: SimulatePayload = request_codec::from_str(&input).unwrap();
        let payload = RawSimulatePayload::from(parsed);
        let blocks: ErrorObjectOwned = payload.clone().parse(1).unwrap_err().into();
        let calls: ErrorObjectOwned = payload.parse(2).unwrap_err().into();
        assert_eq!(blocks.code(), -38026);
        assert_eq!(calls.code(), -32602);
    }

    #[test]
    fn preserves_payload_fields() {
        let input = r#"{"blockStateCalls":[{"calls":[{}]}],"traceTransfers":true,"validation":true,"returnFullTransactions":true}"#;
        let expected = serde_json::from_str::<SimulatePayload<TransactionRequest>>(input).unwrap();
        let parsed = parse(input, 1).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), serde_json::to_value(expected).unwrap());
    }
}
