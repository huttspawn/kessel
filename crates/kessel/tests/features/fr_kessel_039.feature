# Generated from FR-KESSEL-039 (revision 12). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121;
# tests/fixtures/codex/, cut from the live install on 2026-12-19: its version.txt: apesVersion=3127.1.1, codeChangelist=1079924, dbVersion=20261211021423.
Feature: Each unit kind is decoded by its flow, whose processors read the unit's bytes from the byte store

  @criterion-01a24289-b99d-78c1-88ae-4103352bac30
  # crate: the kessel app
  Scenario: The read step reads an entry from its archive
    Given a fixture assets directory cut from the live install holding one bucket file
    When kessel's agent loads it
    Then the bucket's read step read the bucket's bytes from its archive, at the entry's offset, and decompressed them

  @criterion-01a24289-b99d-78c1-88ae-412e08a48662
  # crate: the kessel app
  Scenario: An object is decoded by the read step
    Given a fixture assets directory cut from the live install holding the codex entry cdx.locations.tython.jedi_temple
    When kessel's agent loads it
    Then spice_object, spice_decode and, for each glommed class id, spice_object_class hold rows for that object

  @criterion-01a24321-f2f5-7901-87a5-ee398ed59aaa
  # crate: the kessel app
  Scenario: An object's row is stored with its tree
    Given a fixture assets directory cut from the live install holding the codex entry cdx.locations.tython.jedi_temple
    When kessel's agent loads it
    Then spice_object holds one row for cdx.locations.tython.jedi_temple, naming the tree decode_stream gives for its unit
    And spice holds that tree's node, fact and value rows

  @criterion-01a24321-f2f5-7901-87a5-ee5980010b79
  # crate: the kessel app (the flow documents), with kessel-proc's actions
  Scenario: A conflicting row is ignored
    Given a spice holding a spice_object row for a unit
    When the object flow stores a row for the same unit again
    Then spice_object still holds the first row, unchanged
