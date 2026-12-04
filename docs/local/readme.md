# Dari root repo, buat dan siapkan project di playground/<nama>
cargo run --bin local -- install my-app

# Lihat project lokal
cargo run --bin local -- list

# Hapus satu project (konfirmasi dahulu)
cargo run --bin local -- remove my-app

# Hapus project tanpa prompt
cargo run --bin local -- remove my-app --force

# Kosongkan playground (konfirmasi dahulu)
cargo run --bin local -- remove cleanup

# Ganti project yang sudah ada
cargo run --bin local -- install my-app --force

# `packages/cli` berisi launcher TypeScript; perintah project diteruskan ke Rust.
# Plugin `homeworks` memasang scaffold dan CLI tersebut ke playground.
