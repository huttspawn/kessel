# Generated from FR-KESSEL-035 (revision 7). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Each client.gom's types, class fields and enum members are recorded

  @criterion-01a24289-b833-7b82-87aa-8028fe9e7148
  # crate: kessel-proc
  Scenario: A record's id is read at 0x08
    Given the build's client.gom
    When read_client_gom reads it
    Then spice_gom_type holds each record under the u64 at its offset 0x08

  @criterion-01a24289-b833-7b82-87aa-80399484a5fe
  # crate: kessel-proc
  Scenario: A record's name hash is read at 0x04
    Given the build's client.gom
    When read_client_gom reads it
    Then spice_gom_type records each record's name hash as the u32 at its offset 0x04

  @criterion-01a24289-b833-7b82-87aa-8041996de081
  # crate: kessel-proc
  Scenario: A record's kind comes from its flags
    Given a client.gom record whose flags give (flags >> 3) & 0xF = 3
    When read_client_gom reads it
    Then spice_gom_type records its kind as field

  @criterion-01a24289-b833-7b82-87aa-8058f1dbe51c
  # crate: kessel-proc
  Scenario: A class's parents are recorded
    Given a class record of client.gom
    When read_client_gom reads it
    Then spice_gom_type records the parent ids at its offsets 0x18 and 0x20

  @criterion-01a24289-b833-7b82-87aa-8064a8a3ea01
  # crate: kessel-proc
  Scenario: A field's declared tag is recorded and its default is null
    Given a field record of the live install's client.gom
    When read_client_gom reads it
    Then spice_gom_type records the raw byte at the record's offset 0x20 as its declared tag and records its default as null

  @criterion-01a24289-b833-7b82-87aa-8075e5903e16
  # crate: kessel-proc
  Scenario: A field's enum type is recorded
    Given a field record of the live install's client.gom whose declared tag is 0x05
    When read_client_gom reads it
    Then spice_gom_type records the u64 little-endian at the record's offset 0x21 as the field's enum type

  @criterion-01a24289-b833-7b82-87aa-808237383df1
  # crate: kessel-proc
  Scenario: A class's fields are recorded in order
    Given a class record of client.gom with property refs
    When read_client_gom reads it
    Then spice_gom_field_of holds each property ref's field id at its position

  @criterion-01a24289-b833-7b82-87aa-8099d57121c0
  # crate: kessel-proc
  Scenario: An enum's members are recorded
    Given an enum record of the live install's client.gom
    When read_client_gom reads it
    Then spice_gom_member holds as many member names as the u16 at the record's 0x18 counts, each read through the name-offset table at the u16 offset at 0x1A, at its index
