# API key request signing

Set API_SIGNING_SECRETS to a JSON object mapping API key IDs to independent,
random 32-byte secrets encoded as hex. Store it in the deployment secret
manager. Use the hex text itself as the UTF-8 HMAC key. Listed IDs always
require signatures alongside the bearer key. Unlisted IDs must omit both headers.

Send X-API-Timestamp as Unix milliseconds and X-API-Signature as lowercase
hex HMAC-SHA256 over four UTF-8 lines joined with LF, without a trailing LF.

1. Uppercase HTTP method
2. Original path including the exact query string
3. Lowercase SHA-256 hex of the JSON bytes before parsing, or of zero bytes for no body
4. X-API-Timestamp

API_SIGNATURE_TOLERANCE_MS defaults to 300000 in either direction. Requests
can be replayed within this window. Use TLS and keep clocks synchronized.
