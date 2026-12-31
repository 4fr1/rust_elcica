# Elcica Rust Worker
Backend Rust di Cloudflare Workers via GitHub Actions.

## Statistik harga BTC

Pipeline R terpisah dari Worker Rust dan mengambil hingga 1.000 candle BTC/USDT per jam dari Binance Spot API. Skrip `r-stats/hitung_stats.R` mengabaikan candle yang belum selesai, lalu menulis jumlah observasi, waktu candle terakhir, minimum, maksimum, mean, median, standar deviasi, Q1, dan Q3 ke `data/btc_stats.json`.

Untuk menjalankan secara lokal, pasang paket R `curl` dan `jsonlite`, lalu jalankan `Rscript r-stats/hitung_stats.R` dari root repo. Workflow **Update BTC statistics** dapat dijalankan manual atau otomatis setiap enam jam; workflow akan commit dan push JSON hanya jika isi file berubah.

## Test API post 
curl -X POST https://elcica.xyz/api/ai \
  -H "Content-Type: application/json" \
  -d '{"prompt":"Halo, tes default secret Elcica AI"}'

