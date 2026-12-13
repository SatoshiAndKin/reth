//! Raw request parameter tests across the Alloy client and the Reth RPC server.

use crate::utils::launch_http;
use alloy_json_rpc::codec::RawValue;
use alloy_primitives::U256;
use jsonrpsee::types::error::INVALID_PARAMS_CODE;
use reth_rpc_server_types::RethRpcModule;

#[tokio::test(flavor = "multi_thread")]
async fn test_eth_balance_raw_params() {
    let handle = launch_http(vec![RethRpcModule::Eth]).await;
    let client = handle.http_client().unwrap();

    for params in [
        r#"["0xaa00000000000000000000000000000000000000"]"#,
        r#"[ "0xaa00000000000000000000000000000000000000", "\u006catest" ]"#,
        r#"["0xaa00000000000000000000000000000000000000","0x898753d8fdd8d92c1907ca21e68c7970abd290c647a202091181deec3f30a0b2"]"#,
        r#"["0xaa00000000000000000000000000000000000000",{"blockHash":"0x898753d8fdd8d92c1907ca21e68c7970abd290c647a202091181deec3f30a0b2","requireCanonical":false}]"#,
    ] {
        let params = RawValue::from_string(params.to_owned()).unwrap();
        let balance = client.request::<_, U256>("eth_getBalance", &params).await.unwrap();
        assert_eq!(balance, U256::ZERO, "params: {}", params.get());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn test_eth_balance_invalid_raw_params() {
    let handle = launch_http(vec![RethRpcModule::Eth]).await;
    let client = handle.http_client().unwrap();

    for params in
        ["[]", "[true]", r#"["0xaa00000000000000000000000000000000000000",{"blockHash":false}]"#]
    {
        let params = RawValue::from_string(params.to_owned()).unwrap();
        let error = client.request::<_, U256>("eth_getBalance", &params).await.unwrap_err();
        let response = error.as_error_resp().expect("expected a JSON-RPC error response");
        assert_eq!(response.code, i64::from(INVALID_PARAMS_CODE), "params: {}", params.get());
    }
}
