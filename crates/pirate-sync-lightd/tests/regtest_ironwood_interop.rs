//! Interoperability tests for Regtest across Sapling and Ironwood (Nu6_3) consensus boundaries.

use orchard::{
    builder::{Builder as OrchardBuilder, BundleType},
    bundle::BundleVersion,
    value::NoteValue,
    Anchor as OrchardAnchor,
};
use pirate_core::{
    keys::{ExtendedSpendingKey, IronwoodExtendedSpendingKey},
    read_pirate_transaction,
};
use pirate_params::NetworkType;
use pirate_sync_lightd::{
    check_consensus_branch, check_consensus_branch_with_activation_height,
    client::{CompactIronwoodAction, LightClient, LightClientConfig},
    orchard::{
        full_decrypt::decrypt_orchard_memo_from_raw_tx_with_ivk_bytes,
        trial_decrypt::try_decrypt_compact_orchard_action,
    },
    sapling::full_decrypt::decrypt_memo_from_raw_tx_with_ivk_bytes,
};
use rand::rngs::OsRng;
use zcash_primitives::transaction::{Authorized, TransactionData, TxVersion};
use zcash_protocol::{
    consensus::{BlockHeight, BranchId},
    value::ZatBalance,
};

/// 1. Verify that consensus branch rules on Regtest accept both Sapling and Nu6_3
/// across both pre-activation and post-activation boundaries, while rejecting unknown branches.
#[test]
fn test_regtest_consensus_branch_rules() {
    let sapling_id = "76b809bb";
    let nu6_3_str = format!("{:08x}", u32::from(BranchId::Nu6_3));
    let nu6_3_id = nu6_3_str.as_str();
    let invalid_id = "deadbeef";
    let regtest_activation = Some(200);

    // Pre-activation height (100 < 200)
    let pre_sapling = check_consensus_branch_with_activation_height(
        NetworkType::Regtest,
        100,
        sapling_id,
        regtest_activation,
    )
    .expect("check should succeed");
    assert!(
        pre_sapling.is_valid(),
        "Sapling branch must be valid pre-activation on regtest"
    );
    assert!(pre_sapling.require_match().is_ok());

    let pre_nu6_3 = check_consensus_branch_with_activation_height(
        NetworkType::Regtest,
        100,
        nu6_3_id,
        regtest_activation,
    )
    .expect("check should succeed");
    assert!(
        pre_nu6_3.is_valid(),
        "Nu6_3 branch must be accepted on regtest"
    );
    assert!(pre_nu6_3.require_match().is_ok());

    // Activation height boundary (200)
    let at_act_nu6_3 = check_consensus_branch_with_activation_height(
        NetworkType::Regtest,
        200,
        nu6_3_id,
        regtest_activation,
    )
    .expect("check should succeed");
    assert!(
        at_act_nu6_3.is_valid(),
        "Nu6_3 branch must be valid at activation on regtest"
    );

    let at_act_sapling = check_consensus_branch_with_activation_height(
        NetworkType::Regtest,
        200,
        sapling_id,
        regtest_activation,
    )
    .expect("check should succeed");
    assert!(
        at_act_sapling.is_valid(),
        "Sapling branch must be accepted on regtest at activation for legacy nodes"
    );

    // Post-activation height (e.g. current chain height 6033)
    let post_sapling = check_consensus_branch_with_activation_height(
        NetworkType::Regtest,
        6033,
        sapling_id,
        regtest_activation,
    )
    .expect("check should succeed");
    assert!(
        post_sapling.is_valid(),
        "Legacy Sapling branch must be accepted post-activation on regtest"
    );

    let post_nu6_3 = check_consensus_branch_with_activation_height(
        NetworkType::Regtest,
        6033,
        nu6_3_id,
        regtest_activation,
    )
    .expect("check should succeed");
    assert!(
        post_nu6_3.is_valid(),
        "Nu6_3 branch must be accepted post-activation on regtest"
    );

    // Unknown/invalid branch must be rejected
    let post_invalid = check_consensus_branch_with_activation_height(
        NetworkType::Regtest,
        6033,
        invalid_id,
        regtest_activation,
    )
    .expect("check should succeed");
    assert!(
        !post_invalid.is_valid(),
        "Unknown branch must be rejected on regtest"
    );
    assert!(post_invalid.require_match().is_err());

    // Compare with strict Testnet checks
    let testnet_act = Some(297);
    let testnet_pre_sapling = check_consensus_branch_with_activation_height(
        NetworkType::Testnet,
        100,
        sapling_id,
        testnet_act,
    )
    .unwrap();
    assert!(
        testnet_pre_sapling.is_valid(),
        "Testnet pre-297 must accept Sapling"
    );

    let testnet_post_sapling = check_consensus_branch_with_activation_height(
        NetworkType::Testnet,
        300,
        sapling_id,
        testnet_act,
    )
    .unwrap();
    assert!(
        !testnet_post_sapling.is_valid(),
        "Testnet post-297 must strictly reject legacy Sapling"
    );
}

/// 2. Verify Ironwood (Nu6_3) v6 transaction creation, serialization, parsing,
/// and note decryption (both full memo decryption and compact trial decryption).
#[test]
fn test_regtest_ironwood_v6_transaction_generation_parsing_and_note_decryption() {
    let recipient_key = IronwoodExtendedSpendingKey::master(&[42; 32]).unwrap();
    let recipient_address = recipient_key.to_extended_fvk().address_at(0);
    let recipient_ivk_bytes = recipient_key.to_extended_fvk().to_ivk_bytes();

    let ovk = orchard::keys::OutgoingViewingKey::from([77; 32]);
    let version = BundleVersion::ironwood_v3();
    let mut orchard_builder = OrchardBuilder::new(
        BundleType::DEFAULT,
        version,
        version.default_flags(),
        OrchardAnchor::empty_tree(),
    )
    .expect("OrchardBuilder creation");

    let expected_amount = 75_000u64;
    let mut memo_bytes = [0u8; 512];
    let memo_text = b"Ironwood Nu6_3 Regtest Transaction Memo Payload";
    memo_bytes[..memo_text.len()].copy_from_slice(memo_text);

    orchard_builder
        .add_output(
            Some(ovk),
            recipient_address.inner,
            NoteValue::from_raw(expected_amount),
            memo_bytes,
        )
        .expect("add_output should succeed");

    let (bundle, _) = orchard_builder
        .build::<ZatBalance>(&mut OsRng)
        .expect("build should succeed")
        .expect("bundle should be non-empty");

    let signed_bundle = bundle
        .create_proof(&pirate_core::ironwood_params().proving_key, &mut OsRng)
        .expect("create_proof should succeed")
        .apply_signatures(OsRng, [0; 32], &[])
        .expect("apply_signatures should succeed");

    // Assemble a v6 transaction for Regtest at height 250 (>= Ironwood activation 200)
    let tx_data = TransactionData::<Authorized>::from_parts_v6(
        BranchId::Nu6_3,
        0,
        BlockHeight::from_u32(250),
        None,
        None,
        None,
        Some(signed_bundle.clone()),
    )
    .freeze()
    .expect("freeze transaction");

    // Serialize to raw wire bytes
    let mut raw_tx = Vec::new();
    tx_data.write(&mut raw_tx).expect("write transaction bytes");
    assert!(!raw_tx.is_empty());

    // Parse back using read_pirate_transaction
    let parsed_tx =
        read_pirate_transaction(&raw_tx).expect("read_pirate_transaction should succeed");
    assert_eq!(parsed_tx.version(), TxVersion::V6);
    assert_eq!(parsed_tx.consensus_branch_id(), BranchId::Nu6_3);

    let parsed_bundle = parsed_tx
        .ironwood_bundle()
        .expect("ironwood bundle must be present");
    assert_eq!(parsed_bundle.actions().len(), signed_bundle.actions().len());

    // 1) Full note decryption with recipient's IVK
    let decrypted =
        decrypt_orchard_memo_from_raw_tx_with_ivk_bytes(&raw_tx, 0, &recipient_ivk_bytes, None)
            .expect("decryption should not error")
            .expect("note should decrypt successfully for recipient");

    assert_eq!(decrypted.value, expected_amount);
    assert_eq!(
        decrypted.address,
        recipient_address.inner.to_raw_address_bytes()
    );
    assert_eq!(&decrypted.memo[..memo_text.len()], memo_text);

    // 2) Compact trial decryption using 52-byte compact action
    let first_action = &parsed_bundle.actions()[0];
    let compact_action = CompactIronwoodAction {
        nullifier: first_action.nullifier().to_bytes().to_vec(),
        cmx: first_action.cmx().to_bytes().to_vec(),
        ephemeral_key: first_action.encrypted_note().epk_bytes.to_vec(),
        enc_ciphertext: first_action.encrypted_note().enc_ciphertext[..52].to_vec(),
        out_ciphertext: Vec::new(),
    };

    let compact_decrypted =
        try_decrypt_compact_orchard_action(&compact_action, &recipient_ivk_bytes)
            .expect("trial decryption should not error")
            .expect("compact action must decrypt for recipient");

    assert_eq!(compact_decrypted.value, expected_amount);
    assert_eq!(
        compact_decrypted.address,
        recipient_address.inner.to_raw_address_bytes()
    );
    assert_eq!(
        &compact_decrypted.diversifier,
        recipient_address.inner.diversifier().as_array()
    );

    // 3) Privacy check: unrelated IVK must fail to decrypt
    let unrelated_key = IronwoodExtendedSpendingKey::master(&[99; 32]).unwrap();
    let unrelated_ivk_bytes = unrelated_key.to_extended_fvk().to_ivk_bytes();

    let full_unrelated =
        decrypt_orchard_memo_from_raw_tx_with_ivk_bytes(&raw_tx, 0, &unrelated_ivk_bytes, None)
            .expect("decryption should not error");
    assert!(
        full_unrelated.is_none(),
        "Unrelated IVK must not decrypt full note"
    );

    let compact_unrelated =
        try_decrypt_compact_orchard_action(&compact_action, &unrelated_ivk_bytes)
            .expect("trial decryption should not error");
    assert!(
        compact_unrelated.is_none(),
        "Unrelated IVK must not trial-decrypt compact note"
    );
}

/// 3. Verify Sapling v4 transaction creation, serialization, parsing, and note decryption.
#[test]
fn test_regtest_sapling_v4_transaction_flow_and_decryption() {
    use sapling::note_encryption::{sapling_note_encryption, SaplingDomain};
    use sapling::value::{NoteValue, ValueCommitTrapdoor, ValueCommitment};
    use zcash_note_encryption::Domain;
    use zcash_primitives::transaction::components::sapling::zip212_enforcement;

    let mut rng = rand::rngs::OsRng;
    let mnemonic = ExtendedSpendingKey::generate_mnemonic(None);
    let spending_key = ExtendedSpendingKey::from_mnemonic(&mnemonic).unwrap();
    let xfvk = spending_key.to_extended_fvk();
    let address = xfvk.derive_address(0);
    let recipient_sapling = address.inner;
    let ivk_bytes = xfvk.to_ivk().to_bytes();

    let expected_amount = 100_000u64;
    let value = NoteValue::from_raw(expected_amount);
    let cv = ValueCommitment::derive(value, ValueCommitTrapdoor::random(&mut rng));
    let pirate_net = pirate_core::transaction::PirateNetwork::new(NetworkType::Regtest);
    let enforcement = zip212_enforcement(&pirate_net, BlockHeight::from_u32(100));

    let memo_text = b"Sapling Regtest Test Memo Payload";
    let mut memo_bytes = [0u8; 512];
    memo_bytes[..memo_text.len()].copy_from_slice(memo_text);

    let note = recipient_sapling.create_note(
        value,
        sapling::util::generate_random_rseed(enforcement, &mut rng),
    );
    let cmu = note.cmu();
    let ovk = sapling::keys::OutgoingViewingKey([55; 32]);
    let encryption = sapling_note_encryption(Some(ovk), note, memo_bytes, &mut rng);

    let output = sapling::bundle::OutputDescription::from_parts(
        cv.clone(),
        cmu,
        SaplingDomain::epk_bytes(encryption.epk()),
        encryption.encrypt_note_plaintext(),
        encryption.encrypt_outgoing_plaintext(&cv, &cmu, &mut rng),
        [0u8; 192],
    );

    let bundle = sapling::Bundle::from_parts(
        vec![],
        vec![output],
        ZatBalance::from_i64(0).unwrap(),
        sapling::bundle::Authorized {
            binding_sig: [0u8; 64].into(),
        },
    );

    let tx_data = TransactionData::<Authorized>::from_parts(
        TxVersion::V4,
        BranchId::Sapling,
        0,
        BlockHeight::from_u32(100),
        None,
        None,
        bundle,
        None,
    )
    .freeze()
    .expect("freeze sapling transaction");

    let mut raw_tx = Vec::new();
    tx_data.write(&mut raw_tx).expect("write transaction");

    // Parse transaction
    let parsed = read_pirate_transaction(&raw_tx).expect("read_pirate_transaction");
    assert_eq!(parsed.version(), TxVersion::V4);
    assert_eq!(parsed.consensus_branch_id(), BranchId::Sapling);

    // Decrypt memo
    let decrypted = decrypt_memo_from_raw_tx_with_ivk_bytes(&raw_tx, 0, &ivk_bytes, None)
        .expect("decrypt memo")
        .expect("should decrypt for recipient");

    assert_eq!(decrypted.value, expected_amount);
    assert!(decrypted.memo.starts_with(memo_text));
}

/// 4. Live regtest connectivity, server info, and block ingestion test.
#[tokio::test]
async fn test_live_regtest_connectivity_and_block_ingestion() {
    let endpoint = std::env::var("PIRATE_REGTEST_LIGHTD_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:45467".to_string());
    let config = LightClientConfig::direct(&endpoint);
    let client = LightClient::with_config(config);

    if let Err(e) = client.connect().await {
        println!(
            "Note: Local regtest lightwalletd at {} is unreachable: {}. Skipping live check.",
            endpoint, e
        );
        return;
    }

    let info = client
        .get_lightd_info()
        .await
        .expect("get_lightd_info should succeed");
    assert_eq!(info.chain_name, "regtest");
    assert!(info.block_height > 0);

    // Check consensus branch
    let check = check_consensus_branch(
        NetworkType::Regtest,
        info.block_height,
        &info.consensus_branch_id,
    )
    .expect("check_consensus_branch");
    assert!(
        check.is_valid(),
        "Live regtest consensus branch must be valid"
    );

    // Fetch batch of recent blocks
    let start_height = info.block_height.saturating_sub(10).max(1);
    let blocks = client
        .get_block_range_batched(start_height, info.block_height, 20)
        .await
        .expect("get_block_range_batched");

    assert_eq!(
        blocks.len(),
        (info.block_height - start_height + 1) as usize
    );
    for (i, block) in blocks.iter().enumerate() {
        assert_eq!(block.height, start_height + i as u64);
        assert_eq!(block.hash.len(), 32);
    }
    println!(
        "✓ Successfully validated live regtest lightd at {}: height={}, branch={}, fetched {} blocks",
        endpoint,
        info.block_height,
        info.consensus_branch_id,
        blocks.len()
    );
}
