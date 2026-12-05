# Generated from FR-KESSEL-050 (revision 5). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Each rev 7 kind is decoded by its own flow and processor

  @criterion-01a242e5-42fc-7ac1-ad1b-7b38710055ad
  # crate: kessel-proc
  Scenario: Each decode run of a rev 7 unit is recorded in spice_decode, keyed by the unit's content and its decoder.
    Given a unit of a rev 7 kind in the byte store
    When its read action decodes it
    Then spice_decode holds a row for the unit's content and that decoder, with its status

  @criterion-01a242e5-42fc-7ac1-ad1b-7b4bb13e91c8
  # crate: kessel-proc
  Scenario: A rev 7 processor reads a unit's bytes from the byte store by the unit's hash.
    Given a unit of a rev 7 kind whose bytes are in the byte store and whose archive is not present
    When its read action decodes it
    Then it decodes from the byte store's bytes alone
