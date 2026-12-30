use anyhow::Context;
use axum::{Json, extract::State};
use firefly_server::apitypes::{ApiError, ApiResult};
use pallas_crypto::{hash::Hasher, key::ed25519::PublicKey};
use pallas_primitives::{conway, dijkstra};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{AppState, private_key::PrivateKey};

#[derive(Deserialize, JsonSchema)]
pub struct SignTransactionRequest {
    /// The address of the key to sign the transaction with.
    address: String,
    /// The raw CBOR-encoded transaction to sign.
    transaction: String,
}

#[derive(Serialize, JsonSchema)]
pub struct SignTransactionResponse {
    /// The CBOR-encoded transaction witness set.
    transaction_witness_set: String,
}

pub async fn sign_transaction(
    State(AppState { key_store }): State<AppState>,
    Json(req): Json<SignTransactionRequest>,
) -> ApiResult<Json<SignTransactionResponse>> {
    let Some(private_key) = key_store.find_signing_key(&req.address)? else {
        return Err(ApiError::not_found("No key found for the given address"));
    };

    let tx_bytes = hex::decode(&req.transaction).context("invalid transaction cbor")?;

    let mut serialized_witness_set = vec![];
    if let Ok(tx) = minicbor::decode::<dijkstra::Tx>(&tx_bytes) {
        let witness_set = sign_dijkstra_transaction(private_key, tx);
        minicbor::encode(witness_set, &mut serialized_witness_set).unwrap();
    } else {
        let tx: conway::Tx = minicbor::decode(&tx_bytes).context("Invalid transaction")?;
        let witness_set = sign_conway_transaction(private_key, tx);
        minicbor::encode(witness_set, &mut serialized_witness_set).unwrap();
    }

    Ok(Json(SignTransactionResponse {
        transaction_witness_set: hex::encode(serialized_witness_set),
    }))
}

fn sign_conway_transaction<'b>(
    private_key: &PrivateKey,
    tx: conway::Tx<'b>,
) -> conway::WitnessSet<'b> {
    let b2b = Hasher::<256>::hash_cbor(&tx.transaction_body);
    let signature = private_key.sign(b2b);

    let vkey_bytes: [u8; PublicKey::SIZE] = private_key.public_key().into();
    let signature_bytes: Vec<u8> = signature.as_ref().to_vec();

    let vkey_witness = conway::VKeyWitness {
        vkey: vkey_bytes.to_vec().into(),
        signature: signature_bytes.into(),
    };

    let vkey_witnesses = vec![vkey_witness];
    let vkey_witness_set = vkey_witnesses.try_into().unwrap();
    conway::WitnessSet {
        vkeywitness: Some(vkey_witness_set),
        native_script: None,
        bootstrap_witness: None,
        plutus_v1_script: None,
        plutus_data: None,
        redeemer: None,
        plutus_v2_script: None,
        plutus_v3_script: None,
    }
}

fn sign_dijkstra_transaction<'b>(
    private_key: &PrivateKey,
    tx: dijkstra::Tx<'b>,
) -> dijkstra::WitnessSet<'b> {
    let b2b = Hasher::<256>::hash_cbor(&tx.transaction_body);
    let signature = private_key.sign(b2b);

    let vkey_bytes: [u8; PublicKey::SIZE] = private_key.public_key().into();
    let signature_bytes: Vec<u8> = signature.as_ref().to_vec();

    let vkey_witness = dijkstra::VKeyWitness {
        vkey: vkey_bytes.to_vec().into(),
        signature: signature_bytes.into(),
    };

    let vkey_witnesses = vec![vkey_witness];
    let vkey_witness_set = vkey_witnesses.try_into().unwrap();
    dijkstra::WitnessSet {
        vkeywitness: Some(vkey_witness_set),
        native_script: None,
        bootstrap_witness: None,
        plutus_v1_script: None,
        plutus_data: None,
        redeemer: None,
        plutus_v2_script: None,
        plutus_v3_script: None,
        plutus_v4_script: None,
    }
}
