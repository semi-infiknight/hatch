use litesvm::LiteSVM;
use reserve_core::constants::{
    ATTEST_KIND_BOTH, ATTEST_KIND_DEPOSIT, DLMM_PROGRAM_ID, ED25519_PROGRAM_ID, SEED_BRAND,
    SEED_RESERVE, SEED_TICKET, STATUS_ACTIVE, STATUS_INIT, TICKET_CANCELLED, TICKET_OPEN,
    TOKEN_PROGRAM_ID,
};
use reserve_core::digest::AttestPayload;
use reserve_core::params::Params;
use reserve_core::state::{BrandVault, Reserve, Ticket};
use solana_account::Account;
use solana_address::Address;
use solana_clock::Clock;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_message::{Message, VersionedMessage};
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

const PROGRAM_ID: Address = Address::new_from_array([42u8; 32]);
const NOW: i64 = 1_700_000_000;
const ITEM_PRICE_USD: u64 = 545_000_000;
const STOCK_PRICE_USD: u64 = 78_150_000;
const ITEM_SCALE: u64 = 1_000_000;
const GENESIS_ITEMS: u64 = 2_000;
const INITIAL_RATIO: u64 = 500_000_000;

fn token_program() -> Address {
    Address::new_from_array(TOKEN_PROGRAM_ID)
}

fn ed25519_program() -> Address {
    Address::new_from_array(ED25519_PROGRAM_ID)
}

fn dlmm_program() -> Address {
    Address::new_from_array(DLMM_PROGRAM_ID)
}

fn reserve_pda(base_mint: &Address) -> (Address, u8) {
    Address::find_program_address(&[SEED_RESERVE, base_mint.as_ref()], &PROGRAM_ID)
}

fn brand_pda(quote_mint: &Address) -> (Address, u8) {
    Address::find_program_address(&[SEED_BRAND, quote_mint.as_ref()], &PROGRAM_ID)
}

fn ticket_pda(reserve: &Address, nonce: u64) -> (Address, u8) {
    Address::find_program_address(
        &[SEED_TICKET, reserve.as_ref(), nonce.to_le_bytes().as_ref()],
        &PROGRAM_ID,
    )
}

fn mint_account(authority: Option<&Address>, supply: u64, decimals: u8) -> Vec<u8> {
    let mut data = vec![0u8; 82];
    if let Some(key) = authority {
        data[0..4].copy_from_slice(&1u32.to_le_bytes());
        data[4..36].copy_from_slice(key.as_ref());
    }
    data[36..44].copy_from_slice(&supply.to_le_bytes());
    data[44] = decimals;
    data[45] = 1;
    data
}

fn token_account(mint: &Address, owner: &Address, amount: u64) -> Vec<u8> {
    let mut data = vec![0u8; 165];
    data[0..32].copy_from_slice(mint.as_ref());
    data[32..64].copy_from_slice(owner.as_ref());
    data[64..72].copy_from_slice(&amount.to_le_bytes());
    data[108] = 1;
    data
}

fn account(owner: Address, data: Vec<u8>) -> Account {
    Account {
        lamports: (data.len() as u64 + 128).max(1),
        data,
        owner,
        executable: false,
        rent_epoch: 0,
    }
}

fn program_bytes(program_name: &str) -> Vec<u8> {
    let deploy_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/deploy");
    std::fs::read(deploy_dir.join(format!("{program_name}.so"))).unwrap_or_else(|error| {
        panic!("read {program_name}.so from {deploy_dir:?}: {error} (run cargo build-sbf first)")
    })
}

fn test_params() -> Params {
    Params {
        mint_cap_quote: 1_000_000_000_000,
        redeem_cap_units: 10_000 * ITEM_SCALE,
        ..Params::default()
    }
}

fn params_bytes(params: &Params) -> Vec<u8> {
    let mut out = Vec::with_capacity(70);
    for value in [
        params.redeem_fee_bps,
        params.issue_premium_bps,
        params.max_ratio_move_bps,
        params.sku_fee_bps,
        params.brand_fee_bps,
        params.ops_fee_bps,
        params.max_price_deviation_bps,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    for value in [
        params.ratio_min,
        params.ratio_max,
        params.mint_cap_quote,
        params.redeem_cap_units,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    for value in [
        params.epoch_secs,
        params.max_price_age_secs,
        params.redemption_sla_secs,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    assert_eq!(out.len(), 70);
    out
}

fn instruction(tag: u8, body: &[u8], accounts: Vec<AccountMeta>) -> Instruction {
    let mut data = Vec::with_capacity(1 + body.len());
    data.push(tag);
    data.extend_from_slice(body);
    Instruction {
        program_id: PROGRAM_ID,
        accounts,
        data,
    }
}

fn ed25519_instruction(payload: &[u8], signature: &[u8], public_key: &[u8]) -> Instruction {
    let mut data = vec![0u8; 16];
    data[0] = 1;
    data[2..4].copy_from_slice(&16u16.to_le_bytes());
    data[4..6].copy_from_slice(&u16::MAX.to_le_bytes());
    data[6..8].copy_from_slice(&(16u16 + 64).to_le_bytes());
    data[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
    data[10..12].copy_from_slice(&(16u16 + 64 + 32).to_le_bytes());
    data[12..14].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    data[14..16].copy_from_slice(&u16::MAX.to_le_bytes());
    data.extend_from_slice(signature);
    data.extend_from_slice(public_key);
    data.extend_from_slice(payload);
    Instruction {
        program_id: ed25519_program(),
        accounts: vec![],
        data,
    }
}

struct Fixture {
    svm: LiteSVM,
    payer: Keypair,
    quote_mint: Address,
    base_mint: Address,
    reserve: Address,
    brand: Address,
    quote_vault: Address,
    base_vault: Address,
    buyer_quote: Address,
    buyer_base: Address,
    depositor_base: Address,
    brand_quote_vault: Address,
    share_mint: Address,
    ticket: Address,
}

impl Fixture {
    fn new() -> Self {
        let mut svm = LiteSVM::new().with_precompiles();
        svm.add_program(PROGRAM_ID, &program_bytes("reserve_program"))
            .expect("deploy reserve program");
        svm.add_program(token_program(), &program_bytes("mock_token_program"))
            .expect("deploy mock token program");

        let payer = Keypair::new();
        let quote_mint = Address::new_unique();
        let base_mint = Address::new_unique();
        let (reserve, _) = reserve_pda(&base_mint);
        let (brand, _) = brand_pda(&quote_mint);
        let quote_vault = Address::new_unique();
        let base_vault = Address::new_unique();
        let buyer_quote = Address::new_unique();
        let buyer_base = Address::new_unique();
        let depositor_base = Address::new_unique();
        let brand_quote_vault = Address::new_unique();
        let share_mint = Address::new_unique();
        let (ticket, _) = ticket_pda(&reserve, 1);

        svm.airdrop(&payer.pubkey(), 100_000_000_000)
            .expect("fund payer");
        let token = token_program();
        let accounts: Vec<(Address, Account)> = vec![
            (quote_mint, account(token, mint_account(None, 0, 6))),
            (
                base_mint,
                account(token, mint_account(Some(&reserve), 0, 6)),
            ),
            (share_mint, account(token, mint_account(Some(&brand), 0, 6))),
            (reserve, account(PROGRAM_ID, vec![0u8; Reserve::SIZE])),
            (brand, account(PROGRAM_ID, vec![0u8; BrandVault::SIZE])),
            (ticket, account(PROGRAM_ID, vec![0u8; Ticket::SIZE])),
            (
                quote_vault,
                account(token, token_account(&quote_mint, &reserve, 0)),
            ),
            (
                base_vault,
                account(token, token_account(&base_mint, &reserve, 0)),
            ),
            (
                buyer_quote,
                account(
                    token,
                    token_account(&quote_mint, &payer.pubkey(), 1_000_000_000),
                ),
            ),
            (
                buyer_base,
                account(token, token_account(&base_mint, &payer.pubkey(), 0)),
            ),
            (
                depositor_base,
                account(token, token_account(&base_mint, &payer.pubkey(), 0)),
            ),
            (
                brand_quote_vault,
                account(token, token_account(&quote_mint, &brand, 0)),
            ),
        ];
        for (address, data) in accounts {
            svm.set_account(address, data)
                .unwrap_or_else(|error| panic!("set account {address}: {error}"));
        }

        svm.set_sysvar(&Clock {
            unix_timestamp: NOW,
            ..Clock::default()
        });

        Self {
            svm,
            payer,
            quote_mint,
            base_mint,
            reserve,
            brand,
            quote_vault,
            base_vault,
            buyer_quote,
            buyer_base,
            depositor_base,
            brand_quote_vault,
            share_mint,
            ticket,
        }
    }

    fn transaction(&self, instructions: &[Instruction]) -> VersionedTransaction {
        let blockhash = self.svm.latest_blockhash();
        let message =
            Message::new_with_blockhash(instructions, Some(&self.payer.pubkey()), &blockhash);
        VersionedTransaction::try_new(
            VersionedMessage::Legacy(message),
            &[self.payer.insecure_clone()],
        )
        .expect("sign transaction")
    }

    fn send(&mut self, instructions: &[Instruction]) {
        let tx = self.transaction(instructions);
        if let Err(failed) = self.svm.send_transaction(tx) {
            panic!(
                "transaction failed: {:?} logs: {:#?}",
                failed.err, failed.meta.logs
            );
        }
    }

    fn send_expect_error(&mut self, instructions: &[Instruction]) {
        let tx = self.transaction(instructions);
        assert!(
            self.svm.send_transaction(tx).is_err(),
            "expected the transaction to fail"
        );
    }

    fn account_data(&self, address: Address) -> Vec<u8> {
        self.svm
            .get_account(&address)
            .unwrap_or_else(|| panic!("account {address} exists"))
            .data
    }

    fn read_reserve(&self) -> Reserve {
        Reserve::read(&self.account_data(self.reserve)).expect("reserve decodes")
    }

    fn token_balance(&self, address: Address) -> u64 {
        let data = self.account_data(address);
        u64::from_le_bytes(data[64..72].try_into().unwrap())
    }

    fn mint_supply(&self) -> u64 {
        let data = self.account_data(self.base_mint);
        u64::from_le_bytes(data[36..44].try_into().unwrap())
    }

    fn init_brand_ix(&self) -> Instruction {
        let payer = self.payer.pubkey();
        instruction(
            1,
            &[],
            vec![
                AccountMeta::new(payer, true),
                AccountMeta::new(self.brand, false),
                AccountMeta::new_readonly(self.quote_mint, false),
                AccountMeta::new_readonly(self.share_mint, false),
                AccountMeta::new(self.brand_quote_vault, false),
            ],
        )
    }

    fn init_reserve_ix(&self) -> Instruction {
        let payer = self.payer.pubkey();
        let mut body = vec![6u8, 6u8];
        body.extend_from_slice(&[9u8; 32]);
        body.extend_from_slice(&INITIAL_RATIO.to_le_bytes());
        body.extend_from_slice(&params_bytes(&test_params()));
        instruction(
            0,
            &body,
            vec![
                AccountMeta::new(payer, true),
                AccountMeta::new(self.reserve, false),
                AccountMeta::new_readonly(self.quote_mint, false),
                AccountMeta::new_readonly(self.base_mint, false),
                AccountMeta::new_readonly(self.brand, false),
            ],
        )
    }

    fn set_pool_ix(&self) -> Instruction {
        let payer = self.payer.pubkey();
        instruction(
            2,
            &[],
            vec![
                AccountMeta::new_readonly(payer, true),
                AccountMeta::new(self.reserve, false),
                AccountMeta::new_readonly(Address::new_unique(), false),
                AccountMeta::new_readonly(Address::new_unique(), false),
                AccountMeta::new(self.quote_vault, false),
                AccountMeta::new(self.base_vault, false),
                AccountMeta::new_readonly(self.quote_mint, false),
                AccountMeta::new_readonly(self.base_mint, false),
                AccountMeta::new_readonly(dlmm_program(), false),
            ],
        )
    }

    fn init_all(&mut self) {
        let brand = self.init_brand_ix();
        self.send(&[brand]);
        let reserve = self.init_reserve_ix();
        self.send(&[reserve]);
        let pool = self.set_pool_ix();
        self.send(&[pool]);
    }

    fn attestation(
        &self,
        kind: u8,
        item_price_usd: u64,
        stock_price_usd: u64,
        inventory_delta: u64,
        ts: i64,
    ) -> Vec<Instruction> {
        let payload = AttestPayload {
            reserve: self.reserve.to_bytes(),
            kind,
            item_price_usd,
            stock_price_usd,
            inventory_delta_units: inventory_delta,
            clears_liability_units: 0,
            quote_delta: 0,
            epoch: 0,
            ts,
            nonce: 1,
        }
        .encode();
        let signature = self.payer.sign_message(&payload);
        let verify =
            ed25519_instruction(&payload, signature.as_ref(), self.payer.pubkey().as_ref());
        let sysvar = solana_sdk_ids::sysvar::instructions::id();
        let (program_tag, accounts) = match kind {
            ATTEST_KIND_DEPOSIT => (
                5u8,
                vec![
                    AccountMeta::new_readonly(self.payer.pubkey(), true),
                    AccountMeta::new(self.reserve, false),
                    AccountMeta::new_readonly(sysvar, false),
                    AccountMeta::new(self.base_mint, false),
                    AccountMeta::new(self.depositor_base, false),
                    AccountMeta::new_readonly(token_program(), false),
                    AccountMeta::new(self.quote_vault, false),
                ],
            ),
            ATTEST_KIND_BOTH => (
                3u8,
                vec![
                    AccountMeta::new(self.reserve, false),
                    AccountMeta::new_readonly(sysvar, false),
                    AccountMeta::new(self.quote_vault, false),
                ],
            ),
            _ => (
                4u8,
                vec![
                    AccountMeta::new(self.reserve, false),
                    AccountMeta::new_readonly(sysvar, false),
                    AccountMeta::new(self.quote_vault, false),
                ],
            ),
        };
        let mut data = payload.to_vec();
        data.extend_from_slice(signature.as_ref());
        let attest = instruction(program_tag, &data, accounts);
        vec![verify, attest]
    }

    fn issue_ix(&self, quote_in: u64) -> Instruction {
        let payer = self.payer.pubkey();
        instruction(
            6,
            &quote_in.to_le_bytes(),
            vec![
                AccountMeta::new(payer, true),
                AccountMeta::new(self.reserve, false),
                AccountMeta::new_readonly(self.quote_mint, false),
                AccountMeta::new(self.buyer_quote, false),
                AccountMeta::new(self.base_mint, false),
                AccountMeta::new(self.buyer_base, false),
                AccountMeta::new(self.quote_vault, false),
                AccountMeta::new_readonly(token_program(), false),
            ],
        )
    }

    fn redeem_ix(&self, units: u64) -> Instruction {
        let payer = self.payer.pubkey();
        instruction(
            7,
            &units.to_le_bytes(),
            vec![
                AccountMeta::new(payer, true),
                AccountMeta::new(self.reserve, false),
                AccountMeta::new(self.base_mint, false),
                AccountMeta::new(self.depositor_base, false),
                AccountMeta::new(self.ticket, false),
                AccountMeta::new_readonly(token_program(), false),
                AccountMeta::new(self.quote_vault, false),
            ],
        )
    }

    fn cancel_ix(&self) -> Instruction {
        let payer = self.payer.pubkey();
        instruction(
            8,
            &[],
            vec![
                AccountMeta::new(payer, true),
                AccountMeta::new(self.reserve, false),
                AccountMeta::new(self.ticket, false),
                AccountMeta::new(self.base_mint, false),
                AccountMeta::new(self.depositor_base, false),
                AccountMeta::new_readonly(token_program(), false),
                AccountMeta::new(self.quote_vault, false),
            ],
        )
    }
}

#[test]
fn programs_deploy_and_payer_is_funded() {
    let fixture = Fixture::new();
    assert!(fixture.svm.get_account(&PROGRAM_ID).is_some());
    assert!(fixture.svm.get_account(&fixture.reserve).is_some());
    assert_eq!(
        fixture.svm.get_balance(&fixture.payer.pubkey()),
        Some(100_000_000_000)
    );
}

#[test]
fn init_brand_and_reserve_records_parameters() {
    let mut fixture = Fixture::new();
    let brand = fixture.init_brand_ix();
    fixture.send(&[brand]);

    let decoded = BrandVault::read(&fixture.account_data(fixture.brand)).unwrap();
    assert_eq!(decoded.quote_mint, fixture.quote_mint.to_bytes());
    assert_eq!(decoded.share_mint, fixture.share_mint.to_bytes());
    assert_eq!(decoded.quote_vault, fixture.brand_quote_vault.to_bytes());

    let reserve_ix = fixture.init_reserve_ix();
    fixture.send(&[reserve_ix]);

    let reserve = fixture.read_reserve();
    assert_eq!(reserve.version, 1);
    assert_eq!(reserve.quote_mint, fixture.quote_mint.to_bytes());
    assert_eq!(reserve.base_mint, fixture.base_mint.to_bytes());
    assert_eq!(reserve.brand_vault, fixture.brand.to_bytes());
    assert_eq!(reserve.tokens_per_item, INITIAL_RATIO);
    assert_eq!(reserve.sku_hash, [9u8; 32]);
    assert_eq!(reserve.quote_decimals, 6);
    assert_eq!(reserve.base_decimals, 6);
    assert_eq!(reserve.supply, 0);
    assert_eq!(
        reserve.params.redeem_fee_bps,
        Params::default().redeem_fee_bps
    );
    assert_eq!(reserve.params.epoch_secs, Params::default().epoch_secs);
    assert_eq!(reserve.epoch_start_ts, NOW);
    assert_eq!(reserve.status, STATUS_INIT);
}

#[test]
fn set_pool_activates_the_reserve() {
    let mut fixture = Fixture::new();
    fixture.init_all();
    let reserve = fixture.read_reserve();
    assert_eq!(reserve.status, STATUS_ACTIVE);
    assert_eq!(reserve.quote_vault, fixture.quote_vault.to_bytes());
    assert_eq!(reserve.base_vault, fixture.base_vault.to_bytes());
}

#[test]
fn attest_prices_updates_the_oracle_and_rejects_replays() {
    let mut fixture = Fixture::new();
    fixture.init_all();

    let instructions =
        fixture.attestation(ATTEST_KIND_BOTH, ITEM_PRICE_USD, STOCK_PRICE_USD, 0, NOW);
    fixture.send(&instructions);

    let reserve = fixture.read_reserve();
    assert_eq!(reserve.item_price_usd, ITEM_PRICE_USD);
    assert_eq!(reserve.stock_price_usd, STOCK_PRICE_USD);
    assert_eq!(reserve.prices_ts, NOW);
    assert_eq!(reserve.prices_seq, 1);

    let replay = fixture.attestation(
        ATTEST_KIND_BOTH,
        ITEM_PRICE_USD,
        STOCK_PRICE_USD,
        0,
        NOW - 10,
    );
    fixture.send_expect_error(&replay);

    let unchanged = fixture.read_reserve();
    assert_eq!(unchanged.prices_seq, 1);
    assert_eq!(unchanged.prices_ts, NOW);
}

#[test]
fn genesis_deposit_mints_at_ratio_and_issue_prices_above_cap() {
    let mut fixture = Fixture::new();
    fixture.init_all();

    let attest = fixture.attestation(ATTEST_KIND_BOTH, ITEM_PRICE_USD, STOCK_PRICE_USD, 0, NOW);
    fixture.send(&attest);

    let genesis = fixture.attestation(
        ATTEST_KIND_DEPOSIT,
        ITEM_PRICE_USD,
        STOCK_PRICE_USD,
        GENESIS_ITEMS * ITEM_SCALE,
        NOW,
    );
    fixture.send(&genesis);

    let reserve = fixture.read_reserve();
    assert_eq!(reserve.inventory_units, GENESIS_ITEMS * ITEM_SCALE);
    let expected_supply = reserve.inventory_units * INITIAL_RATIO / ITEM_SCALE;
    assert_eq!(reserve.supply, expected_supply);
    assert_eq!(fixture.mint_supply(), expected_supply);
    assert_eq!(
        fixture.token_balance(fixture.depositor_base),
        expected_supply
    );

    let quote_in = 1_000_000u64;
    let issue = fixture.issue_ix(quote_in);
    fixture.send(&[issue]);

    let after = fixture.read_reserve();
    assert!(after.supply > reserve.supply);
    assert_eq!(fixture.mint_supply(), after.supply);
    assert_eq!(
        fixture.token_balance(fixture.buyer_quote),
        1_000_000_000 - quote_in
    );
    assert_eq!(fixture.token_balance(fixture.quote_vault), quote_in);
    assert!(after.liability_units > 0);
    let implied =
        (quote_in as u128) * 1_000_000_000_000u128 / (after.supply - reserve.supply) as u128;
    assert!(
        implied >= after.nav_quote_q12 as u128,
        "issuance must not be below NAV"
    );
}

#[test]
fn issue_without_genesis_supply_is_rejected() {
    let mut fixture = Fixture::new();
    fixture.init_all();
    let attest = fixture.attestation(ATTEST_KIND_BOTH, ITEM_PRICE_USD, STOCK_PRICE_USD, 0, NOW);
    fixture.send(&attest);

    let issue = fixture.issue_ix(1_000_000);
    fixture.send_expect_error(&[issue]);

    let reserve = fixture.read_reserve();
    assert_eq!(reserve.supply, 0);
    assert_eq!(fixture.mint_supply(), 0);
    assert_eq!(fixture.token_balance(fixture.buyer_quote), 1_000_000_000);
}

#[test]
fn redeem_opens_a_ticket_and_cancel_restores_the_burn() {
    let mut fixture = Fixture::new();
    fixture.init_all();

    let attest = fixture.attestation(ATTEST_KIND_BOTH, ITEM_PRICE_USD, STOCK_PRICE_USD, 0, NOW);
    fixture.send(&attest);
    let genesis = fixture.attestation(
        ATTEST_KIND_DEPOSIT,
        ITEM_PRICE_USD,
        STOCK_PRICE_USD,
        GENESIS_ITEMS * ITEM_SCALE,
        NOW,
    );
    fixture.send(&genesis);

    let before = fixture.read_reserve();
    let units = ITEM_SCALE;
    let redeem = fixture.redeem_ix(units);
    fixture.send(&[redeem]);

    let after = fixture.read_reserve();
    assert_eq!(after.claims_units, units);
    assert_eq!(after.tickets_opened, 1);
    let burned = before.supply - after.supply;
    assert_eq!(after.supply + burned, before.supply);
    assert!(
        burned > INITIAL_RATIO,
        "fee must make the burn dearer than the plain ratio"
    );

    let ticket = Ticket::read(&fixture.account_data(fixture.ticket)).unwrap();
    assert_eq!(ticket.units, units);
    assert_eq!(ticket.tokens_burned, burned);
    assert_eq!(ticket.status, TICKET_OPEN);
    assert_eq!(ticket.owner, fixture.payer.pubkey().to_bytes());

    let cancel = fixture.cancel_ix();
    fixture.send(&[cancel]);

    let restored = fixture.read_reserve();
    assert_eq!(restored.supply, before.supply);
    assert_eq!(restored.claims_units, 0);
    let ticket = Ticket::read(&fixture.account_data(fixture.ticket)).unwrap();
    assert_eq!(ticket.status, TICKET_CANCELLED);
}
