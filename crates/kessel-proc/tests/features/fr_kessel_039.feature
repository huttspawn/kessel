# Generated from FR-KESSEL-039 (revision 7). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Each unit kind is decoded by its flow, whose processors read the unit's bytes from the byte store

  @criterion-01a2428e-7a41-7bd0-8281-b33b0176f901
  # crate: kessel-proc
  Scenario: unpack turns a fanned-out object into a row
    Given a fanned-out row that reaches its child flow as one field holding an object
    When unpack.store runs
    Then the stored row holds that object's fields as its columns

  @criterion-01a24321-f2f5-7901-87a5-ee20960432e2
  # crate: kessel-proc
  Scenario: decode_stream starts by the unit's kind
    Given a unit of kind node from the live install
    When decode_stream is given its content and kind node
    Then it decodes the inner object that starts at byte 33 of the region after the empty field stream

  @criterion-01a24321-f2f5-7901-87a5-ee4a25976149
  # crate: kessel-proc
  Scenario: decode_stream reads nothing from spice
    Given a unit of kind object in the byte store and no spice database open
    When decode_stream decodes it
    Then it gives its tree without reading spice
