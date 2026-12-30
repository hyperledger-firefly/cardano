use anyhow::Context;
use axum::{Json, extract::State};
use firefly_server::apitypes::{ApiResult, Context as _};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{AppState, utils::NewTx};

#[derive(Deserialize, JsonSchema)]
pub struct SubmitTransactionRequest {
    /// The address of the key to sign the transaction with.
    address: String,
    /// The raw CBOR-encoded transaction to submit.
    transaction: String,
}

#[derive(Serialize, JsonSchema)]
pub struct SubmitTransactionResponse {
    /// The ID of the submitted transaction
    txid: String,
}

pub async fn submit_transaction(
    State(AppState {
        blockchain, signer, ..
    }): State<AppState>,
    Json(req): Json<SubmitTransactionRequest>,
) -> ApiResult<Json<SubmitTransactionResponse>> {
    let transaction_bytes = hex::decode(&req.transaction)?;
    let mut transaction = NewTx::decode_for_era(&transaction_bytes, blockchain.era().await?)?;
    signer
        .sign(req.address, &mut transaction)
        .await
        .context("could not sign transaction")?;
    let txid = blockchain
        .submit(transaction)
        .await
        .context("could not submit transaction")?;
    Ok(Json(SubmitTransactionResponse { txid }))
}
