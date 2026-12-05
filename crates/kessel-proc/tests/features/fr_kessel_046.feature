# Generated from FR-KESSEL-046 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: A rev 7 processor decodes as far as the bytes are proved, keeps buffers as offsets, and records what it did not read

  @criterion-01a242e5-424f-72d3-8894-29026260a858
  # crate: kessel-proc
  Scenario: A decode run records in spice_decode the number of bytes no proven layout covered.
    Given a unit of a rev 7 kind some of whose bytes no proven layout covers
    When its read action decodes it
    Then spice_decode records the number of those bytes as its bytes unread

  @criterion-01a242e5-424f-72d3-8894-29128b2fd1d6
  # crate: kessel-proc (its amx module)
  Scenario: A unit whose proven layout covers every byte records no bytes unread.
    Given an .amx file from the live install, which the knowledge documents read to its last byte
    When read_amx decodes it
    Then spice_decode records 0 bytes unread

  @criterion-01a242e5-424f-72d3-8894-292127077dfe
  # crate: kessel-proc
  Scenario: A buffer's offset and size are facts of the unit's tree.
    Given a unit of a rev 7 kind that holds a buffer
    When its read action decodes it
    Then its tree holds the buffer's offset and size as facts

  @criterion-01a242e5-424f-72d3-8894-2937310c092c
  # crate: kessel-proc
  Scenario: No spice_value holds a buffer's bytes.
    Given a unit of a rev 7 kind that holds a buffer
    When its read action decodes it
    Then no spice_value holds the buffer's bytes

  @criterion-01a242e5-424f-72d3-8894-294fdd167cee
  # crate: kessel-proc (its dds module)
  Scenario: A buffer's bytes are read back from the unit's bytes in the byte store at the offset and size its facts give.
    Given a decoded DDS texture from the live install whose unit bytes are in the byte store
    When the agent reads the unit's bytes at its pixel data's offset and size
    Then those bytes are the texture's pixel data
