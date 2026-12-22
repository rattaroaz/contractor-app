# Payments

Card and ACH payment links use a Stripe-shaped adapter. Sandbox only until production keys are approved.

Webhook verification follows https://docs.stripe.com/webhooks: HMAC-SHA256 of `timestamp.raw_body` compared to `Stripe-Signature` `v1`, with a 5 minute tolerance. Duplicate `event_id` values are ignored. Partial payments allocate to the invoice balance. Refunds restore the balance.

Agents cannot create payment links or refunds.
