# login_google

Đăng nhập Google trong cửa sổ webview của hệ điều hành rồi lấy cookie phiên. Tách từ
[ytm-rs](https://github.com/grapedjuice/ytm-rs) (GPL-3.0). Dùng được như một crate Rust
và như một **skill** của Claude Code.

- `SKILL.md`: hướng dẫn để Claude Code thêm đăng nhập Google vào một dự án Rust.
- `src/`: crate `google-login`.
- `examples/sign_in.rs`: thử đăng nhập thật, chỉ in số lượng cookie.

## Cài skill vào Claude Code

```bash
git clone https://github.com/Tuanmetal32/login_google ~/.claude/skills/google-login
```

Sau đó Claude Code nhận skill `google-login` khi bạn nhắc tới đăng nhập Google trong dự án Rust.

## Dùng crate

```toml
[dependencies]
google-login = { git = "https://github.com/Tuanmetal32/login_google" }
```

Xem `SKILL.md` để biết các bước đầy đủ, yêu cầu theo nền tảng và các giới hạn đã biết.

## Chạy thử

```bash
cargo test
cargo run --example sign_in -- ./profile
```

Lưu ý: chưa biên dịch và kiểm thử trên máy này vì chưa cài Rust; cần chạy `cargo test`
trên máy có Rust và thư viện WebKitGTK để xác nhận.

## Giấy phép

GPL-3.0-or-later, kế thừa từ ytm-rs. Xem `LICENSE`.
