# Generated from FR-KESSEL-055 (revision 5). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_room decodes a room file to one record per placed instance and its properties

  @criterion-01a242e5-44b3-78c0-b609-527b73f73e9b
  # crate: kessel-proc (its room module)
  Scenario: Each instance of a room is a record holding its instance id and its asset id.
    Given a room .dat from Hutta on the live install
    When read_room decodes it
    Then its tree holds one record per instance, each with its u64 instance id and u64 asset id

  @criterion-01a242e5-44b3-78c0-b609-528925a115c0
  # crate: kessel-proc (its room module)
  Scenario: Each instance record holds its three u8 fields as unsigned integers in the slots u8_a, u8_b and u8_c, in file order.
    Given a room .dat from Hutta on the live install
    When read_room decodes it
    Then each instance record holds the u8 after its magic as u8_a, the u8 after its asset id as u8_b and the u8 after its property byte length as u8_c, each a spice_value with tag 0x101

  @criterion-01a242e5-44b3-78c0-b609-5294f9814949
  # crate: kessel-proc (its room module)
  Scenario: A room property is a fact whose field is its u32 key read little-endian.
    Given a room .dat from Hutta on the live install holding an instance with a position property
    When read_room decodes it
    Then the position property is a fact of that instance's record whose field is 4f77e269

  @criterion-01a242e5-44b3-78c0-b609-52a03c002a84
  # crate: kessel-proc (its room module)
  Scenario: A room property's value is tagged 0x200 + its property type.
    Given a room .dat from Hutta on the live install holding an instance with a position property (type 6, vec3)
    When read_room decodes it
    Then the position property's value is a spice_value with tag 0x206

  @criterion-01a242e9-a08d-7fa3-b2f9-0e1e46744989
  # crate: kessel-proc (its room module)
  Scenario: Each instance record holds its property count and its property byte length.
    Given a room .dat from Hutta on the live install
    When read_room decodes it
    Then each instance record holds its u32 property count and its u32 property byte length
