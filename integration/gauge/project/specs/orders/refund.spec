# Refund
tags: orders

## Full refund
tags: smoke

* Sign in as "An"
* Pay an order of "500"
* Refund "500"
* The balance is "0"

## Refund more than was paid
tags: regression

* Sign in as "An"
* Pay an order of "500"
* Refund "700"
* The balance is "0"
