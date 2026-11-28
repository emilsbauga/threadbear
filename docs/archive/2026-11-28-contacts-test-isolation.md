# Contacts isolation for native app tests

The native Swift app test run emitted CoreData errors from failed connections
to `com.apple.contactsd.persistence`, referring to the user's AddressBook store.
No explicit Contacts calls were found in the searched app sources. An AppKit
service is a plausible trigger, but the logs have no calling stack and do not
establish a successful read of contact contents.

The existing test guards prevented visible windows, activation and modal
dialogs. They did not restrict Contacts files or system-service lookups.
This was a medium-priority test-isolation gap, requiring test-support code
rather than a change to product features.

The test-only `ModalGuard` now installs a process-local Contacts sandbox when
the test bundle loads, before discovery or execution. Installation failure
ends the test process. The policy denies Contacts stores and Contacts service
lookups, including in child processes. It changes no host settings, is not
linked into normal app launches, and leaves SwiftPM's manifest sandbox intact.
It does not claim to isolate every kind of personal data.

Verification used the shared native implementation with synthetic files and
nonexistent service names only. Four regression tests passed: installation,
file read/write denials and symlink handling, service lookup denials, and
inheritance across a worker's exec. The app suite then passed in157 seconds
and the dock suite in4 seconds. Runner typecheck, lint and the Swift-app
dependency guard also passed. No personal Contacts files were inspected.
