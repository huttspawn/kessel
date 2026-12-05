# Generated from FR-KESSEL-027 (revision 7). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Spice keeps the raw bytes of every unit it decodes once, by content, in a byte store on disk

  @criterion-01a24289-b5b7-76c3-9cef-f753fb1281b1
  # crate: the kessel app
  Scenario: A decoded unit's bytes are in the byte store under their sha256
    Given a build kessel's agent has loaded
    When a unit spice decoded is looked up in the byte store by its content hash
    Then the byte store returns bytes whose sha256 is that hash

  @criterion-01a24289-b5b7-76c3-9cef-f78905306b70
  # crate: the kessel app
  Scenario: Spice rows carry a unit's hash, not its bytes
    Given a build kessel's agent has loaded
    When the spice tables are read
    Then no row holds a unit's raw bytes

  @criterion-01a24289-b5b7-76c3-9cef-f7917a3a1f1e
  # crate: the kessel app
  Scenario: A loaded build decodes again from the byte store alone
    Given a build kessel's agent has loaded
    And the build's archives are no longer present
    When one of its units is decoded again
    Then it decodes from the bytes the byte store holds
