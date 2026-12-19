# Feature Specification: Photo Albums

**Feature Branch**: `001-photo-albums`

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Browse albums (Priority: P1)

A user sees their albums by date.

### User Story 2 - Reorder albums (Priority: P2)

A user drags an Album to a new position.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST group photos into albums by date
- **FR-002**: System MUST let users drag albums to reorder them
- **FR-003**: System MUST keep the order after restart (see SC-001)

### Key Entities

- **Album**: A dated group of photos
- **Photo**: An image inside an Album

## Success Criteria *(mandatory)*

- **SC-001**: Reordering persists across restarts in 100% of trials
