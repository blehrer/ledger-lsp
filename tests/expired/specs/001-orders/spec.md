# Feature Specification: Orders

### User Story 1 - Download orders as `csv_v1` (Priority: P1)

A clerk downloads the orders. Each has a `state_log`.

- **FR-001**: An order MUST keep every change in its `state_log` field.
- **FR-002**: An order MUST keep its `price`.
- **FR-003**: Orders MUST be read by `old-orders.ts` in `src/orders`.
- **FR-004**: The `coupon` field is deprecated and MUST be ignored.
- **SC-001**: An auditor can read the `state_log` of any order
  and its `price`.
