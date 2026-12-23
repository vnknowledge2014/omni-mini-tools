# GraphProtocol integration & pin — v1.4.1

> **Superseded:** đã nâng cấp lên [GAP v1.5.0 (`735dd86`, milestone `M19`)](21-gap-v1.5.0.md). Tài liệu này được giữ lại làm hồ sơ lịch sử M18.

Cập nhật: 2026-12-18.

> Tài liệu trước đó: [GAP v1.4.0](19-gap-v1.4.0.md) (`78d355d`, milestone `M17`) · [GAP v1.3.0](07-gap-v1.3.0.md) (`ee23f7a`, milestone `M16`).

## 1. Trạng thái upstream & Workspace Pin

`../GraphProtocol` đang ở bản **GAP v1.4.1** (milestone `M18`):

| Trường | Giá trị |
|---|---|
| Commit (`HEAD`) | `01fd2e687a6b912081cc81f910f57775747f1e11` |
| Nhánh / `origin/main` | `feat/m18-v1.4.1-s1-decision-v2` (`HEAD == origin/main`, 0 commit behind, working tree sạch) |
| Chuỗi commit chính M18 | `97b7b88` (Gemini Decision 2, Jev 1.16 LTSafe, native `gap-net` HTTPS TLS) → `5a87948` (`LockFreeLog` heap slots + boxed `EmbeddedGateway` toggles) → `2e2190a` (`laya_serve` `0.6.0`/`Vega-U` + `jev_lts`) → `01fd2e6` (clippy/rustfmt/SecretString fixes) |
| Version nội bộ | `v1.4.1` (`CHANGELOG.md` milestone `M18`, `WP-M18-01`..`WP-M18-04`, `ADR-054`) |
| Rust / Resolver | `resolver = "3"`, `rust-version = "1.98.1"` (`edition = "2021"` cho Omni Utility crates) |

## 2. Các năng lực GAP v1.4.1 (`M18`) đã áp dụng

Kế thừa trọn bộ 12 sharded branches + `EmbeddedGateway` + `ThreadPerCore` (`SO_REUSEPORT`) + `GAPB` v1 + `[gateway.fast_path]` từ `v1.4.0`, nâng cấp `v1.4.1` bổ sung:

| Năng lực M18 | Thành phần Omni Utility áp dụng | Ghi chú kiến trúc |
|---|---|---|
| **`NOUL` 2-key `{"true","false"}` criteria (`GQL-025`, `RTE-047`)** | `crates/omni-utility-gap/src/decide.rs`, `gap-server` (`builtin_dispatch.rs`) | `OmniUtilityDecisionService` chấm điểm `criteria` 2 khoá `true`/`false` cho `DecisionQuestionKind::Noul` với prior nhẹ từ `score_noul`, giữ `output_tokens == 0`, bảo toàn `score_noul` khi `criteria` rỗng và fail-safe `p_yes = 0.05` khi phát hiện prompt injection. `gap-server` validate chặt `criteria` của `NOUL` phải rỗng hoặc đúng 2 khoá `"true"` & `"false"`. |
| **`[router]` v2 không bị ghi đè (`gemini_decisions`, `jev_lts`, `laya_serve`)** | `crates/omni-utility-gap/src/gateway.rs`, `configs/gap.toml`, `configs/gap.prod.toml`, `omni-utility-server` | `build_omni_utility_gateway` chỉ cài `OmniUtilityDecisionService` cục bộ khi `[router].provider == RouterProviderConfig::Disabled` (mặc định). Khi cấu hình provider v2 (`gemini_decisions` / `gemini_decision_2`, `jev_lts`, `laya_serve` kèm `min_confidence`, `max_len`, `use_system_ca_bundle`, `pqc_tls_mode`, `tls_ca_secret`), quyền wiring thuộc về `gap-server` (`--features s1` cho backend từ xa hoặc degrade `GAP_DISCOVERY_DEGRADED` an toàn ở build tối giản). |
| **Native `gap-net` PQC HTTPS TLS & Runtime fixes kế thừa** | `gap-s1`, `gap-exec`, `gap-server`, `omni-utility-server` | Thừa hưởng heap-allocated `LockFreeLog` slots (`gap-exec`), `Box::pin` trên `EmbeddedGateway` mode toggles (`gap-server`), và logging `router_provider` trong `omni-utility-server`. Default build của `omni-utility-server` vẫn tinh gọn (không kéo `gap-s1`/`candle` trừ khi bật `--features s1`). |

## 3. Lệnh kiểm chứng

```bash
./scripts/check_gap_version.sh
git -C ../GraphProtocol status -s
cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server -- --check
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
cargo check -p omni-utility-server --features s1
cargo test --workspace
python3 scripts/check_plans.py
diff -q crates/omni-utility-core/data/tools.json docs/registry/tools.json
cargo tree -p omni-utility-server | grep gap-
```

> Lưu ý: Tuyệt đối không sửa `../GraphProtocol`, không chạy `cargo fmt --all`, và không chạy `scripts/gen_plans.py`.
