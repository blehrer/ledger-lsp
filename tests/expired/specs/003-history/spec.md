# Feature Specification: History

- **FR-001**: Orders with the legacy `state_log` field MUST be converted to events.
- **FR-002**: The `price` is never removed, and the removed `old-orders.ts` stays out.
- **FR-003**: The `kind` input is removed from `OrderLine`.
