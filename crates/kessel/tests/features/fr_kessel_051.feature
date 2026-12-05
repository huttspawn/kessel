# Generated from FR-KESSEL-051 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Every load's check counts, per kind, files told against units decoded, bytes unread, and the files no kind matched

  @criterion-01a242e5-43f5-79b1-8f61-c5c41af27838
  # crate: kessel-proc
  Scenario: A file no kind matched is counted under its first four bytes.
    Given a loaded build holding /resources/global.dep, which no kind matches
    When the check runs
    Then spice_check counts it under its first four bytes
