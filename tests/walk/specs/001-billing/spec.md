# Feature Specification: Billing

## User Scenarios

### User Story 1 - Pay a bill (Priority: P1)

A customer pays, as FR-001 says.

**Acceptance Scenarios**:

1. The total is right (SC-001).

### User Story 2 - Get a refund (Priority: P2)

A customer asks for the money back.

## Requirements

- **FR-001**: The system MUST store every Payment
- **FR-002**: The system MUST refund a payment, whatever
  way it was made, within the time that
  SC-001 sets
  - a partial refund follows 003:FR-001
- **FR-003**: Depends on FR-004
- **FR-004**: Depends on FR-003, and FR-004 explains itself
- **FR-005**: Nothing cites this one

### Key Entities

- **Payment**: Money that a customer sent

## Success Criteria

- **SC-001**: Nine of ten payments take under a minute
- **SC-002**: No payment is lost
- **SC-003**: Every refund is logged
