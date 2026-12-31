#!/usr/bin/env Rscript

main <- function() {
  if (!requireNamespace("curl", quietly = TRUE) ||
      !requireNamespace("jsonlite", quietly = TRUE)) {
    stop("Install the required R packages: curl and jsonlite.", call. = FALSE)
  }

  endpoint <- "https://api.binance.com/api/v3/klines?symbol=BTCUSDT&interval=1h&limit=1000"
  response <- curl::curl_fetch_memory(
    endpoint,
    handle = curl::new_handle(
      useragent = "rust-elcica-btc-stats/1.0",
      timeout = 30,
      followlocation = TRUE
    )
  )

  if (response$status_code != 200L) {
    stop(
      sprintf("Binance API returned HTTP %s.", response$status_code),
      call. = FALSE
    )
  }

  payload <- tryCatch(
    jsonlite::fromJSON(rawToChar(response$content), simplifyVector = FALSE),
    error = function(error) {
      stop("Could not parse the Binance API response as JSON.", call. = FALSE)
    }
  )

  if (!is.list(payload) || length(payload) == 0L || !is.list(payload[[1L]])) {
    stop("Binance API returned no candle data.", call. = FALSE)
  }

  if (any(lengths(payload) < 7L)) {
    stop("Binance API returned malformed candle data.", call. = FALSE)
  }

  close_prices <- vapply(payload, function(candle) as.numeric(candle[[5L]]), numeric(1))
  close_times <- vapply(payload, function(candle) as.numeric(candle[[7L]]), numeric(1))
  completed <- close_times < as.numeric(Sys.time()) * 1000
  close_prices <- close_prices[completed]
  close_times <- close_times[completed]

  if (length(close_prices) < 2L ||
      any(!is.finite(close_prices)) ||
      any(close_prices <= 0)) {
    stop("Not enough valid completed BTC candles to calculate statistics.", call. = FALSE)
  }

  quartiles <- stats::quantile(close_prices, probs = c(0.25, 0.75), names = FALSE)
  latest_candle <- as.POSIXct(
    max(close_times) / 1000,
    origin = "1970-01-01",
    tz = "UTC"
  )

  result <- list(
    asset = "BTC",
    quote = "USDT",
    source = "Binance Spot API",
    interval = "1h",
    observations = length(close_prices),
    latest_completed_candle_utc = format(latest_candle, "%Y-%m-%dT%H:%M:%SZ", tz = "UTC"),
    stats = list(
      min = min(close_prices),
      max = max(close_prices),
      mean = mean(close_prices),
      median = stats::median(close_prices),
      standard_deviation = stats::sd(close_prices),
      q1 = unname(quartiles[[1L]]),
      q3 = unname(quartiles[[2L]])
    )
  )

  output_path <- file.path("data", "btc_stats.json")
  dir.create(dirname(output_path), recursive = TRUE, showWarnings = FALSE)
  temporary_path <- tempfile(pattern = "btc_stats-", tmpdir = dirname(output_path))
  on.exit(unlink(temporary_path), add = TRUE)

  jsonlite::write_json(
    result,
    path = temporary_path,
    auto_unbox = TRUE,
    pretty = TRUE,
    digits = 15
  )

  if (!file.rename(temporary_path, output_path)) {
    stop(sprintf("Could not write statistics to %s.", output_path), call. = FALSE)
  }

  message(sprintf("Wrote BTC statistics for %s completed hourly candles.", length(close_prices)))
}

main()
