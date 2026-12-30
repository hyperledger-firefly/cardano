use crate::streams::BlockInfo;
use anyhow::Result;
use pallas_crypto::hash::Hasher;
use pallas_primitives::{babbage, conway, dijkstra};
use pallas_traverse::ComputeHash as _;
use utxorpc_spec::utxorpc::v1alpha::cardano;

pub struct UtxorpcAdapter {}

impl UtxorpcAdapter {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn convert_block(&self, info: &BlockInfo) -> Result<balius_runtime::Block> {
        let header = cardano::BlockHeader {
            slot: info.block_slot.unwrap_or_default(),
            hash: hex::decode(&info.block_hash).unwrap().into(),
            height: info.block_height.unwrap_or_default(),
        };
        let body = cardano::BlockBody {
            tx: info.transactions.iter().map(|tx| convert_tx(tx)).collect(),
        };
        let block = cardano::Block {
            header: Some(header),
            body: Some(body),
            timestamp: 0,
        };
        Ok(balius_runtime::Block::Cardano(block))
    }
}

fn hash_tx(data: &[u8]) -> Vec<u8> {
    let mut decoder = minicbor::Decoder::new(data);
    decoder.array().unwrap();
    let start = decoder.position();
    decoder.skip().unwrap();
    let end = decoder.position();
    Hasher::<256>::hash(&data[start..end]).to_vec()
}

fn convert_plutus_data(data: dijkstra::PlutusData) -> cardano::PlutusData {
    let inner = match data {
        dijkstra::PlutusData::Constr(con) => {
            let mut constr = cardano::Constr {
                tag: con.tag as u32,
                any_constructor: con.any_constructor.unwrap_or_default(),
                ..cardano::Constr::default()
            };
            for field in con.fields.to_vec() {
                constr.fields.push(convert_plutus_data(field));
            }
            cardano::plutus_data::PlutusData::Constr(constr)
        }
        dijkstra::PlutusData::Map(map) => {
            let mut new_map = cardano::PlutusDataMap::default();
            for (key, value) in map.to_vec() {
                new_map.pairs.push(cardano::PlutusDataPair {
                    key: Some(convert_plutus_data(key)),
                    value: Some(convert_plutus_data(value)),
                });
            }
            cardano::plutus_data::PlutusData::Map(new_map)
        }
        dijkstra::PlutusData::BigInt(int) => {
            let inner = match int {
                dijkstra::BigInt::Int(i) => {
                    let value: i128 = i.into();
                    cardano::big_int::BigInt::Int(value as i64)
                }
                dijkstra::BigInt::BigUInt(i) => {
                    cardano::big_int::BigInt::BigUInt(i.to_vec().into())
                }
                dijkstra::BigInt::BigNInt(i) => {
                    cardano::big_int::BigInt::BigNInt(i.to_vec().into())
                }
            };
            cardano::plutus_data::PlutusData::BigInt(cardano::BigInt {
                big_int: Some(inner),
            })
        }
        dijkstra::PlutusData::BoundedBytes(bytes) => {
            cardano::plutus_data::PlutusData::BoundedBytes(bytes.to_vec().into())
        }
        dijkstra::PlutusData::Array(array) => {
            let mut new_array = cardano::PlutusDataArray::default();
            for item in array.to_vec() {
                new_array.items.push(convert_plutus_data(item));
            }
            cardano::plutus_data::PlutusData::Array(new_array)
        }
    };
    cardano::PlutusData {
        plutus_data: Some(inner),
    }
}

fn convert_native_conway_script(script: &conway::NativeScript) -> cardano::NativeScript {
    fn convert_native_script_list(scripts: &[conway::NativeScript]) -> cardano::NativeScriptList {
        let mut new_list = cardano::NativeScriptList::default();
        for script in scripts {
            new_list.items.push(convert_native_conway_script(script));
        }
        new_list
    }
    use cardano::native_script::NativeScript as InnerNativeScript;
    let inner = match script {
        conway::NativeScript::ScriptPubkey(hash) => {
            InnerNativeScript::ScriptPubkey(hash.to_vec().into())
        }
        conway::NativeScript::ScriptAll(scripts) => {
            InnerNativeScript::ScriptAll(convert_native_script_list(scripts))
        }
        conway::NativeScript::ScriptAny(scripts) => {
            InnerNativeScript::ScriptAny(convert_native_script_list(scripts))
        }
        conway::NativeScript::ScriptNOfK(k, scripts) => {
            InnerNativeScript::ScriptNOfK(cardano::ScriptNOfK {
                k: u32::try_from(*k).unwrap_or_default(),
                scripts: scripts.iter().map(convert_native_conway_script).collect(),
            })
        }
        conway::NativeScript::InvalidBefore(t) => InnerNativeScript::InvalidBefore(*t),
        conway::NativeScript::InvalidHereafter(t) => InnerNativeScript::InvalidHereafter(*t),
    };
    cardano::NativeScript {
        native_script: Some(inner),
    }
}

fn convert_native_dijkstra_script(script: &dijkstra::NativeScript) -> cardano::NativeScript {
    fn convert_native_script_list(scripts: &[dijkstra::NativeScript]) -> cardano::NativeScriptList {
        let mut new_list = cardano::NativeScriptList::default();
        for script in scripts {
            new_list.items.push(convert_native_dijkstra_script(script));
        }
        new_list
    }
    use cardano::native_script::NativeScript as InnerNativeScript;
    let inner = match script {
        dijkstra::NativeScript::ScriptPubkey(hash) => {
            InnerNativeScript::ScriptPubkey(hash.to_vec().into())
        }
        dijkstra::NativeScript::ScriptAll(scripts) => {
            InnerNativeScript::ScriptAll(convert_native_script_list(scripts))
        }
        dijkstra::NativeScript::ScriptAny(scripts) => {
            InnerNativeScript::ScriptAny(convert_native_script_list(scripts))
        }
        dijkstra::NativeScript::ScriptNOfK(k, scripts) => {
            InnerNativeScript::ScriptNOfK(cardano::ScriptNOfK {
                k: u32::try_from(*k).unwrap_or_default(),
                scripts: scripts.iter().map(convert_native_dijkstra_script).collect(),
            })
        }
        dijkstra::NativeScript::InvalidBefore(t) => InnerNativeScript::InvalidBefore(*t),
        dijkstra::NativeScript::InvalidHereafter(t) => InnerNativeScript::InvalidHereafter(*t),
        dijkstra::NativeScript::ScriptRequireGuard(_) => unimplemented!("can't represent these"),
    };
    cardano::NativeScript {
        native_script: Some(inner),
    }
}

fn convert_conway_script(script: &conway::ScriptRef) -> cardano::script::Script {
    match script {
        conway::ScriptRef::NativeScript(script) => {
            cardano::script::Script::Native(convert_native_conway_script(script))
        }
        conway::ScriptRef::PlutusV1Script(script) => {
            cardano::script::Script::PlutusV1(script.0.to_vec().into())
        }
        conway::ScriptRef::PlutusV2Script(script) => {
            cardano::script::Script::PlutusV2(script.0.to_vec().into())
        }
        conway::ScriptRef::PlutusV3Script(script) => {
            cardano::script::Script::PlutusV3(script.0.to_vec().into())
        }
    }
}

fn convert_dijkstra_script(script: &dijkstra::ScriptRef) -> cardano::script::Script {
    match script {
        dijkstra::ScriptRef::NativeScript(script) => {
            cardano::script::Script::Native(convert_native_dijkstra_script(script))
        }
        dijkstra::ScriptRef::PlutusV1Script(script) => {
            cardano::script::Script::PlutusV1(script.0.to_vec().into())
        }
        dijkstra::ScriptRef::PlutusV2Script(script) => {
            cardano::script::Script::PlutusV2(script.0.to_vec().into())
        }
        dijkstra::ScriptRef::PlutusV3Script(script) => {
            cardano::script::Script::PlutusV3(script.0.to_vec().into())
        }
        dijkstra::ScriptRef::PlutusV4Script(script) => {
            cardano::script::Script::PlutusV4(script.0.to_vec().into())
        }
    }
}

fn convert_txi(real_input: &dijkstra::TransactionInput) -> cardano::TxInput {
    cardano::TxInput {
        tx_hash: real_input.transaction_id.to_vec().into(),
        output_index: real_input.index as u32,
        as_output: None,
        redeemer: None,
    }
}

type TransactionOutput<'b, S> = babbage::GenTransactionOutput<
    'b,
    babbage::GenPostAlonzoTransactionOutput<'b, dijkstra::Value, S>,
>;

fn convert_txo<S, F>(real_output: &TransactionOutput<S>, map_script: F) -> cardano::TxOutput
where
    F: Fn(&S) -> cardano::script::Script,
{
    use pallas_primitives::{alonzo, dijkstra};
    let mut output = cardano::TxOutput::default();
    match real_output {
        TransactionOutput::Legacy(txo) => {
            output.address = txo.address.to_vec().into();
            if let Some(hash) = txo.datum_hash {
                output.datum = Some(cardano::Datum {
                    hash: hash.to_vec().into(),
                    ..cardano::Datum::default()
                });
            }
            match &txo.amount {
                alonzo::Value::Coin(c) => {
                    output.coin = Some(to_bigint(*c));
                }
                alonzo::Value::Multiasset(c, assets) => {
                    output.coin = Some(to_bigint(*c));
                    for (policy_id, policy_assets) in assets.iter() {
                        let assets = policy_assets
                            .iter()
                            .map(|(name, amount)| cardano::Asset {
                                name: name.to_vec().into(),
                                quantity: Some(cardano::asset::Quantity::OutputCoin(to_bigint(
                                    *amount,
                                ))),
                            })
                            .collect();
                        output.assets.push(cardano::Multiasset {
                            policy_id: policy_id.to_vec().into(),
                            assets,
                            ..cardano::Multiasset::default()
                        });
                    }
                }
            }
        }
        TransactionOutput::PostAlonzo(txo) => {
            output.address = txo.address.to_vec().into();
            if let Some(datum_option) = txo.datum_option.as_deref() {
                let mut datum = cardano::Datum::default();
                match datum_option {
                    dijkstra::DatumOption::Hash(hash) => {
                        datum.hash = hash.to_vec().into();
                    }
                    dijkstra::DatumOption::Data(data) => {
                        let mut cbor = vec![];
                        minicbor::encode(data, &mut cbor).expect("infallible");
                        datum.hash = data.0.compute_hash().to_vec().into();
                        datum.payload = Some(convert_plutus_data((*data.0).clone()));
                        datum.original_cbor = cbor.into();
                    }
                }
            }
            match &txo.value {
                dijkstra::Value::Coin(c) => {
                    output.coin = Some(to_bigint(*c));
                }
                dijkstra::Value::Multiasset(c, assets) => {
                    output.coin = Some(to_bigint(*c));
                    for (policy_id, policy_assets) in assets.iter() {
                        let assets = policy_assets
                            .iter()
                            .map(|(name, amount)| cardano::Asset {
                                name: name.to_vec().into(),
                                quantity: Some(cardano::asset::Quantity::OutputCoin(to_bigint(
                                    amount.into(),
                                ))),
                            })
                            .collect();
                        output.assets.push(cardano::Multiasset {
                            policy_id: policy_id.to_vec().into(),
                            assets,
                            ..cardano::Multiasset::default()
                        });
                    }
                }
            }
            if let Some(script) = txo.script_ref.as_deref() {
                let inner = map_script(script);
                output.script = Some(cardano::Script {
                    script: Some(inner),
                });
            }
        }
    }
    output
}

fn convert_tx(bytes: &[u8]) -> cardano::Tx {
    let mut tx = cardano::Tx {
        hash: hash_tx(bytes).into(),
        ..cardano::Tx::default()
    };
    if let Ok(real_tx) = minicbor::decode::<dijkstra::Tx>(bytes) {
        for real_input in &real_tx.transaction_body.inputs {
            tx.inputs.push(convert_txi(real_input));
        }
        for real_output in real_tx.transaction_body.outputs.iter() {
            tx.outputs
                .push(convert_txo(real_output, convert_dijkstra_script));
        }
    } else {
        let real_tx: conway::Tx = minicbor::decode(bytes).unwrap();
        for real_input in &real_tx.transaction_body.inputs {
            tx.inputs.push(convert_txi(real_input));
        }
        for real_output in &real_tx.transaction_body.outputs {
            tx.outputs
                .push(convert_txo(real_output, convert_conway_script));
        }
    }
    tx
}
fn to_bigint(value: u64) -> cardano::BigInt {
    cardano::BigInt {
        big_int: Some(cardano::big_int::BigInt::Int(value as i64)),
    }
}
