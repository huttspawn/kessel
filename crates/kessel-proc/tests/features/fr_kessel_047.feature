# Generated from FR-KESSEL-047 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Slots outside the GOM are labels and values carry a tag no other format shares

  @criterion-01a242e5-42a3-70f1-a64d-9f349cb09854
  # crate: kessel-proc (its room module)
  Scenario: An unsigned value in a room record is a spice_value with tag 0x101.
    Given a room .dat from Hutta on the live install
    When read_room decodes it
    Then each instance record's u8_a is a spice_value with tag 0x101

  @criterion-01a242e5-42a3-70f1-a64d-9f6a17dd521e
  # crate: kessel-proc (its room module)
  Scenario: A room blob property (type 9) is a spice_value with tag 0x209 whose text is the sha256 of the blob.
    Given a room .dat from the live install holding a terrain heightmap instance, whose heightmap property (key a3ab26ae) is a blob
    When read_room decodes it
    Then the heightmap property's value is a spice_value with tag 0x209 whose text is the sha256 of the blob

  @criterion-01a242e5-42a3-70f1-a64d-9f790bddacc6
  # crate: kessel-proc (its room module)
  Scenario: The byte store keeps the blob a 0x209 value names.
    Given a decoded room .dat from the live install holding a terrain heightmap blob
    When the agent reads the byte store at the sha256 the blob's 0x209 value holds in text
    Then the byte store gives the blob's bytes
