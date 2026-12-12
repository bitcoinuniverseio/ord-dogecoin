use std::{fmt::Formatter, str::FromStr};

use bitcoin::Network;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

use crate::drc20::script_key::ScriptKey;
use crate::inscription_id::InscriptionId;

use super::*;

/*
 * IMPLEMENTATION-HANDOFF [DG-WP-11] DG-A-026
 * Coverage: DG-DRC-INPUT-VALIDATION. Defects: DG-F10, DG-F11.
 * Preparation 20260919-0438 only. Executable behavior is unchanged.
 * Current baseline: f7d1e17ded3ae136cfd17bf53e62d298035bcc90.
 * Observed: This pinned parser requires exactly4 UTF8 bytes; Core legacy listing input currently accepts
 * a different1-to32 ASCII rule.
 * Sources: SRC-DRC-PARSER tick.rs and params.rs; SRC-TAP-SPEC distinguishes token standards.
 * Dependencies: DG-WP-04, DG-WP-05.
 * 1. Preserve this ledger rule unless authoritative compatibility evidence justifies a versioned change;
 * repair clients instead of relaxing the parser to match an incorrect UI.
 * 2. Export or document conformance vectors for ASCII/multibyte4-byte tickers, case normalization and
 * invalid byte lengths; share vectors with Core and backend-apis validation.
 * 3. Keep maximum decimals and atomic amount semantics aligned with params.rs and operation decisions;
 * record any unresolved reference disagreement explicitly.
 * Verify: From ord-dogecoin: cargo test drc20; cross-run the same independently sourced vectors in
 * frontend/backend validation tests.
 * Acceptance: Exact input/output amounts match API/wallet/ledger and no error path masquerades as a
 * genuinely empty market. Every protocol remains discoverable and usable without unrelated visual
 * redesign.
 * Migration/rollback: Retain wire atomic-string compatibility and restore last accepted UI artifact if
 * regressions occur. No data rewrite from reformatted display quantities.
 */
pub const LEGACY_TICK_BYTE_COUNT: usize = 4;
pub const MIN_TICK_BYTE_COUNT: usize = 1;
pub const MAX_TICK_BYTE_COUNT: usize = 6;
/// Dogecoin mainnet activation block height for extended DRC-20 tickers
/// (1, 2, 3, 5, and 6 UTF-8 bytes). Legacy 4-byte tickers remain active
/// from genesis; extended tickers activate at block 6,495,900.
pub const DRC20_EXTENDED_TICK_ACTIVATION_HEIGHT: u64 = 6_495_900;
const LOWER_TICK_HEX_BYTES: usize = MAX_TICK_BYTE_COUNT * 4;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tick(Box<[u8]>);

impl FromStr for Tick {
  type Err = DRC20Error;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    let bytes = s.as_bytes();

    if !(MIN_TICK_BYTE_COUNT..=MAX_TICK_BYTE_COUNT).contains(&bytes.len()) || s.contains('|') {
      return Err(DRC20Error::InvalidTickLen(s.to_string()));
    }

    Ok(Self(bytes.to_vec().into_boxed_slice()))
  }
}

impl Tick {
  pub fn parse_at_height(s: &str, network: Network, height: u64) -> Result<Self, DRC20Error> {
    let tick = Self::from_str(s)?;
    let extended_active =
      network != Network::Bitcoin || height >= DRC20_EXTENDED_TICK_ACTIVATION_HEIGHT;
    if !extended_active && tick.0.len() != LEGACY_TICK_BYTE_COUNT {
      return Err(DRC20Error::InvalidTickLen(s.to_string()));
    }
    Ok(tick)
  }

  pub fn as_str(&self) -> &str {
    // NOTE: Tick comes from &str by from_str,
    // so it could be calling unwrap when convert to str
    std::str::from_utf8(&self.0).unwrap()
  }

  pub fn to_lowercase(&self) -> LowerTick {
    LowerTick::new(&self.as_str().to_lowercase())
  }
}

impl Serialize for Tick {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: Serializer,
  {
    self.as_str().serialize(serializer)
  }
}

impl<'de> Deserialize<'de> for Tick {
  fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
  where
    D: Deserializer<'de>,
  {
    Self::from_str(&String::deserialize(deserializer)?)
      .map_err(|e| de::Error::custom(format!("deserialize tick error: {}", e)))
  }
}

impl Display for Tick {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.as_str())
  }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LowerTick(Box<[u8]>);

impl LowerTick {
  fn new(str: &str) -> Self {
    LowerTick(str.as_bytes().to_vec().into_boxed_slice())
  }

  pub fn as_str(&self) -> &str {
    std::str::from_utf8(&self.0).unwrap()
  }

  pub fn hex(&self) -> String {
    let mut data = [0u8; LOWER_TICK_HEX_BYTES];
    let len = self.0.len();
    data[..len].copy_from_slice(&self.0);
    data[LOWER_TICK_HEX_BYTES - 1] = len as u8;
    hex::encode(data)
  }

  pub fn min_hex() -> String {
    hex::encode([0u8; LOWER_TICK_HEX_BYTES])
  }

  pub fn max_hex() -> String {
    hex::encode([0xffu8; LOWER_TICK_HEX_BYTES])
  }
}

impl Display for LowerTick {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.as_str())
  }
}

pub fn script_tick_id_key(
  script: &ScriptKey,
  tick: &Tick,
  inscription_id: &InscriptionId,
) -> String {
  format!(
    "{}_{}_{}",
    script,
    tick.to_lowercase().hex(),
    inscription_id
  )
}

pub fn min_script_tick_id_key(script: &ScriptKey, tick: &Tick) -> String {
  script_tick_key(script, tick)
}

pub fn max_script_tick_id_key(script: &ScriptKey, tick: &Tick) -> String {
  // because hex format of `InscriptionId` will be 0~f, so `g` is greater than `InscriptionId.to_string()` in bytes order
  format!("{}_{}_g", script, tick.to_lowercase().hex())
}

pub fn script_tick_key(script: &ScriptKey, tick: &Tick) -> String {
  format!("{}_{}", script, tick.to_lowercase().hex())
}

pub fn min_script_tick_key(script: &ScriptKey) -> String {
  format!("{}_{}", script, LowerTick::min_hex())
}

pub fn max_script_tick_key(script: &ScriptKey) -> String {
  format!("{}_{}", script, LowerTick::max_hex())
}

#[expect(dead_code, reason = "retained for legacy serialized DRC-20 keys")]
pub fn deserialize_script_tick_key(
  serialized: &str,
  network: Network,
) -> Option<(ScriptKey, Tick)> {
  // Split the string by '_'
  let parts: Vec<&str> = serialized.splitn(2, '_').collect();

  // Ensure there are exactly two parts
  if parts.len() != 2 {
    return None;
  }

  // Attempt to parse `ScriptKey` from the first part
  let script = ScriptKey::from_str(parts[0], network);

  if script.is_none() {
    return None;
  }

  // Attempt to parse `Tick` from the second part
  let tick_hex = parts[1];
  let lower_tick = hex::decode(tick_hex).ok()?;

  if lower_tick.len() != LOWER_TICK_HEX_BYTES {
    return None;
  }

  let len = lower_tick[LOWER_TICK_HEX_BYTES - 1] as usize;
  if !(MIN_TICK_BYTE_COUNT..LOWER_TICK_HEX_BYTES).contains(&len) {
    return None;
  }

  let tick_str = std::str::from_utf8(&lower_tick[..len]).ok()?;
  let tick = Tick::from_str(tick_str).ok()?;

  // Return the deserialized `(ScriptKey, Tick)` tuple
  Some((script.unwrap(), tick))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn accepts_1_to_6_utf8_byte_tickers() {
    for valid in ["x", "do", "dog", "dogi", "dogey", "dogeco", "🐸", "ééé", " ab "] {
      let parsed = Tick::from_str(valid).unwrap();
      assert_eq!(parsed.as_str(), valid);
    }
  }

  #[test]
  fn rejects_empty_overlong_and_pipe_tickers() {
    for invalid in ["", "toolong", "éééé", "|", "a|bc", "dog|i"] {
      assert!(Tick::from_str(invalid).is_err(), "expected {invalid:?} to fail");
    }
  }

  #[test]
  fn lower_tick_hex_folds_unicode_case_and_separates_nul_suffixes() {
    assert_eq!(
      Tick::from_str("φOG").unwrap().to_lowercase().hex(),
      Tick::from_str("ΦOG").unwrap().to_lowercase().hex()
    );
    assert_eq!(
      Tick::from_str("DOGEY").unwrap().to_lowercase().hex(),
      Tick::from_str("dogey").unwrap().to_lowercase().hex()
    );
    // 6-byte uppercase Unicode that expands when lowercased fits in LOWER_TICK_HEX_BYTES.
    let expanded = Tick::from_str("İİİ").unwrap().to_lowercase().hex();
    assert!(expanded > LowerTick::min_hex());
    assert!(expanded < LowerTick::max_hex());
    // Trailing NUL bytes do not collide with shorter tickers.
    assert_ne!(
      Tick::from_str("a").unwrap().to_lowercase().hex(),
      Tick::from_str("a\0").unwrap().to_lowercase().hex()
    );
  }

  #[test]
  fn mainnet_height_gate_activates_extended_tickers_at_6_495_900() {
    let before = DRC20_EXTENDED_TICK_ACTIVATION_HEIGHT - 1;
    let at = DRC20_EXTENDED_TICK_ACTIVATION_HEIGHT;

    for legacy in ["dogi", "DOGI", "🐸"] {
      assert!(Tick::parse_at_height(legacy, Network::Bitcoin, before).is_ok());
      assert!(Tick::parse_at_height(legacy, Network::Bitcoin, at).is_ok());
    }

    for extended in ["x", "do", "dog", "dogey", "dogeco", "ééé"] {
      assert!(
        Tick::parse_at_height(extended, Network::Bitcoin, before).is_err(),
        "expected {extended:?} to be rejected before activation height {at}"
      );
      assert!(
        Tick::parse_at_height(extended, Network::Bitcoin, at).is_ok(),
        "expected {extended:?} to be accepted at activation height {at}"
      );
      assert!(Tick::parse_at_height(extended, Network::Regtest, 1).is_ok());
    }

    for invalid in ["", "toolong", "a|bc"] {
      assert!(Tick::parse_at_height(invalid, Network::Bitcoin, at).is_err());
    }
  }
}
