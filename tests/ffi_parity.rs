//! FFI parity tests: compare each FFI export result with direct pure-Rust call.
//! One test per export case. Only tests the simpler pure-logic exports (no map loading).

use abi_stable::std_types::{ROption, RResult};
use drift_program::controller::position::PositionDirection;
use drift_program::math::margin::MarginRequirementType;
use drift_program::state::perp_market::PerpMarket;
use drift_program::state::spot_market::{SpotBalanceType, SpotMarket};
use drift_program::state::user::{Order, PerpPosition, SpotPosition, OrderType, MarketType, OrderTriggerCondition};

use drift_ffi_sys::exports::*;

fn make_order(ot: OrderType, price: u64, triggered: bool) -> Order {
    let mut o = Order::default();
    o.market_index = 0;
    o.base_asset_amount = 100_000_000;
    o.price = price;
    o.slot = 100;
    o.set_order_type(ot).unwrap();
    o.set_market_type(MarketType::Perp).unwrap();
    o.set_direction(PositionDirection::Long).unwrap();
    o.set_status(drift_program::state::user::OrderStatus::Open).unwrap();
    o.set_reduce_only(false);
    o.set_post_only(false);
    let tc = if triggered {
        OrderTriggerCondition::TriggeredAbove
    } else {
        OrderTriggerCondition::Above
    };
    o.set_trigger_condition(tc).unwrap();
    o
}

fn make_perp_market() -> PerpMarket {
    let mut m = PerpMarket::default();
    m.market_index = 0;
    m.margin_ratio_initial = 1000;
    m.margin_ratio_maintenance = 500;
    m.amm.oracle_source = drift_program::state::oracle::OracleSource::Pyth;
    m.amm.sqrt_k = 1_000_000_000_000u128;
    m.amm.peg_multiplier = 200_000_000_000_000u128;
    m.amm.base_asset_amount_with_amm = 100_000_000_000i128;
    m.amm.quote_asset_amount = 2_000_000_000_000i128;
    m.number_of_users = 1;
    m.contract_type = drift_program::state::perp_market::ContractType::Perpetual;
    m
}

fn make_spot_market() -> SpotMarket {
    let mut m = SpotMarket::default();
    m.market_index = 0;
    m.initial_asset_weight = 8000;   // 80%
    m.maintenance_asset_weight = 6000;
    m.initial_liability_weight = 12000; // 120%
    m.maintenance_liability_weight = 10500;
    m.decimals = 6;
    m
}

// ── parity tests ──────────────────────────────────────────────────────────────

#[test]
fn parity_ffi_version() {
    let v = ffi_version();
    assert!(!v.is_empty());
    assert_eq!(v, env!("CARGO_PKG_VERSION"));
}

#[test]
fn parity_order_is_limit_order_true() {
    let o = make_order(OrderType::Limit, 200_000_000, false);
    assert!(order_is_limit_order(&o));
}

#[test]
fn parity_order_is_limit_order_false() {
    let o = make_order(OrderType::Market, 200_000_000, false);
    assert!(!order_is_limit_order(&o));
}

#[test]
fn parity_order_triggered() {
    let o = make_order(OrderType::Limit, 200_000_000, true);
    assert!(order_triggered(&o));
    let o2 = make_order(OrderType::Limit, 200_000_000, false);
    assert!(!order_triggered(&o2));
}

#[test]
fn parity_perp_position_is_available() {
    let pos = PerpPosition::default();
    assert!(perp_position_is_available(&pos));
    let mut pos2 = PerpPosition::default();
    pos2.base_asset_amount = 100;
    assert!(!perp_position_is_available(&pos2));
}

#[test]
fn parity_perp_position_is_open_position() {
    let pos = PerpPosition::default();
    assert!(!perp_position_is_open_position(&pos));
    let mut pos2 = PerpPosition::default();
    pos2.base_asset_amount = 100;
    assert!(perp_position_is_open_position(&pos2));
}

#[test]
fn parity_spot_position_is_available() {
    let pos = SpotPosition::default();
    assert!(spot_position_is_available(&pos));
}

#[test]
fn parity_perp_market_get_open_interest() {
    let market = make_perp_market();
    let ffi_val = perp_market_get_open_interest(&market);
    let rust_val = market.get_open_interest();
    assert_eq!(ffi_val.0, rust_val);
}

#[test]
fn parity_perp_market_get_protected_maker_params() {
    let market = make_perp_market();
    let ffi_val = perp_market_get_protected_maker_params(&market);
    let rust_val = market.get_protected_maker_params();
    assert_eq!(ffi_val.limit_price_divisor, rust_val.limit_price_divisor);
    assert_eq!(ffi_val.dynamic_offset, rust_val.dynamic_offset);
    assert_eq!(ffi_val.tick_size, rust_val.tick_size);
}

#[test]
fn parity_perp_market_get_margin_ratio() {
    let market = make_perp_market();
    let size = drift_ffi_sys::types::compat::u128(1_000_000);
    match perp_market_get_margin_ratio(&market, size, MarginRequirementType::Initial, false) {
        RResult::ROk(ffi_val) => {
            let rust_val = market.get_margin_ratio(size.0, MarginRequirementType::Initial, false).unwrap();
            assert_eq!(ffi_val, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_order_get_limit_price_with_oracle() {
    let o = make_order(OrderType::Limit, 200_000_000, false);
    let tick_size: u64 = 100;
    match order_get_limit_price(&o, Some(200_000_000i64), None, 100, tick_size, false, None, None) {
        RResult::ROk(ffi_val) => {
            let rust_val = o.get_limit_price(Some(200_000_000), None, 100, tick_size, false, None, None).unwrap();
            assert_eq!(ffi_val, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_order_get_limit_price_without_oracle() {
    let o = make_order(OrderType::Limit, 200_000_000, false);
    let tick_size: u64 = 100;
    match order_get_limit_price(&o, None, None, 100, tick_size, false, None, None) {
        RResult::ROk(ffi_val) => {
            let rust_val = o.get_limit_price(None, None, 100, tick_size, false, None, None).unwrap();
            assert_eq!(ffi_val, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_order_is_resting_limit_order() {
    let o = make_order(OrderType::Limit, 200_000_000, false);
    match order_is_resting_limit_order(&o, 100) {
        RResult::ROk(ffi_val) => {
            let rust_val = o.is_resting_limit_order(100).unwrap();
            assert_eq!(ffi_val, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_perp_position_get_unrealized_pnl() {
    let mut pos = PerpPosition::default();
    pos.base_asset_amount = 100_000_000;
    pos.quote_asset_amount = 20_000_000;
    pos.market_index = 0;
    let oracle_price: i64 = 200_000_000;
    match perp_position_get_unrealized_pnl(&pos, oracle_price) {
        RResult::ROk(ffi_val) => {
            let rust_val = pos.get_unrealized_pnl(oracle_price).unwrap();
            assert_eq!(ffi_val.0, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_perp_position_get_claimable_pnl() {
    let mut pos = PerpPosition::default();
    pos.base_asset_amount = 100_000_000;
    pos.quote_asset_amount = 20_000_000;
    pos.market_index = 0;
    let oracle_price: i64 = 200_000_000;
    let excess = drift_ffi_sys::types::compat::i128(0);
    match perp_position_get_claimable_pnl(&pos, oracle_price, excess) {
        RResult::ROk(ffi_val) => {
            let rust_val = pos.get_claimable_pnl(oracle_price, 0).unwrap();
            assert_eq!(ffi_val.0, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_perp_position_worst_case_base_asset_amount() {
    let mut pos = PerpPosition::default();
    pos.base_asset_amount = 100_000_000;
    pos.market_index = 0;
    let oracle_price: i64 = 200_000_000;
    let market = make_perp_market();
    match perp_position_worst_case_base_asset_amount(&pos, oracle_price, market.contract_type) {
        RResult::ROk(ffi_val) => {
            let rust_val = pos.worst_case_base_asset_amount(oracle_price, market.contract_type).unwrap();
            assert_eq!(ffi_val.0, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_spot_position_get_token_amount() {
    let mut pos = SpotPosition::default();
    pos.scaled_balance = 100_000_000;
    pos.balance_type = SpotBalanceType::Deposit;
    pos.market_index = 0;
    let market = make_spot_market();
    match spot_position_get_token_amount(&pos, &market) {
        RResult::ROk(ffi_val) => {
            let rust_val = pos.get_token_amount(&market).unwrap();
            assert_eq!(ffi_val.0 as u128, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_spot_position_get_signed_token_amount() {
    let mut pos = SpotPosition::default();
    pos.scaled_balance = 100_000_000;
    pos.balance_type = SpotBalanceType::Deposit;
    pos.market_index = 0;
    let market = make_spot_market();
    match spot_position_get_signed_token_amount(&pos, &market) {
        RResult::ROk(ffi_val) => {
            let rust_val = pos.get_signed_token_amount(&market).unwrap();
            assert_eq!(ffi_val.0, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_math_calculate_auction_price() {
    let o = make_order(OrderType::Limit, 200_000_000, false);
    let tick_size: u64 = 100;
    let oracle_price = ROption::RSome(200_000_000i64);
    match math_calculate_auction_price(&o, 105, tick_size, oracle_price, false) {
        RResult::ROk(ffi_val) => {
            let rust_val = drift_program::math::auction::calculate_auction_price(&o, 105, tick_size, Some(200_000_000), false).unwrap();
            assert_eq!(ffi_val, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_math_calculate_net_user_pnl() {
    let market = make_perp_market();
    let oracle_price: i64 = 200_000_000;
    match math_calculate_net_user_pnl(&market.amm, oracle_price) {
        RResult::ROk(ffi_val) => {
            let rust_val = drift_program::math::amm::calculate_net_user_pnl(&market.amm, oracle_price).unwrap();
            assert_eq!(ffi_val.0, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_spot_market_get_margin_ratio() {
    let market = make_spot_market();
    match spot_market_get_margin_ratio(&market, MarginRequirementType::Initial) {
        RResult::ROk(ffi_val) => {
            let rust_val = market.get_margin_ratio(&MarginRequirementType::Initial).unwrap();
            assert_eq!(ffi_val, rust_val);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_user_get_spot_position() {
    let mut user = drift_program::state::user::User::default();
    let mut pos = SpotPosition::default();
    pos.scaled_balance = 100_000_000;
    pos.market_index = 0;
    pos.balance_type = SpotBalanceType::Deposit;
    user.spot_positions[0] = pos;
    match user_get_spot_position(&user, 0) {
        RResult::ROk(ffi_val) => {
            let rust_val = user.get_spot_position(0).unwrap();
            assert_eq!(ffi_val.scaled_balance, rust_val.scaled_balance);
            assert_eq!(ffi_val.balance_type, rust_val.balance_type);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}

#[test]
fn parity_user_get_perp_position() {
    let mut user = drift_program::state::user::User::default();
    let mut pos = PerpPosition::default();
    pos.base_asset_amount = 100_000_000;
    pos.quote_asset_amount = 20_000_000;
    pos.market_index = 0;
    user.perp_positions[0] = pos;
    match user_get_perp_position(&user, 0) {
        RResult::ROk(ffi_val) => {
            let rust_val = user.get_perp_position(0).unwrap();
            assert_eq!(ffi_val.market_index, rust_val.market_index);
            assert_eq!(ffi_val.base_asset_amount, rust_val.base_asset_amount);
        }
        RResult::RErr(e) => panic!("FFI error: {}", e),
    }
}
