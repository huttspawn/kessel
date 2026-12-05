# Generated from FR-KESSEL-039 (revision 7). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Each unit kind is decoded by its flow, whose processors read the unit's bytes from the byte store

  @criterion-01a24289-b99d-78c1-88ae-4103352bac30
  # crate: the kessel app
  Scenario: A processor reads unit bytes from the byte store
    Given a unit event carrying a content hash and kind
    And the build's archives are not open
    When the unit's flow runs
    Then its processor reads the unit's bytes from the byte store by that hash

  @criterion-01a24289-b99d-78c1-88ae-411e7a72c6a0
  # crate: the kessel app
  Scenario: A unit fans out one child event per row
    Given a string table unit holding entries
    When its flow runs
    Then one child event is emitted for each entry

  @criterion-01a24289-b99d-78c1-88ae-412e08a48662
  # crate: the kessel app
  Scenario: An object unit reaches the object flow
    Given a unit event of kind object
    When the flows run
    Then spice_object, spice_decode and, for each glommed class id, spice_object_class hold rows for that unit

  @criterion-01a2428e-7a41-7bd0-8281-b34f351d3c9e
  # crate: the kessel app
  Scenario: Every fan-out child flow is unpack.store
    Given kessel's flow documents
    When the child flows of each fan-out are listed
    Then each is unpack.store

  @criterion-01a24321-f2f5-7901-87a5-ee398ed59aaa
  # crate: the kessel app (the flow documents), with kessel-proc's actions
  Scenario: An object's row is stored with its tree
    Given a unit event of kind object from the live install
    When the object flow runs
    Then its spice_object row is stored once, after decode_stream, naming its tree

  @criterion-01a24321-f2f5-7901-87a5-ee5980010b79
  # crate: the kessel app (the flow documents), with kessel-proc's actions
  Scenario: A conflicting row is ignored
    Given a spice holding a spice_object row for a unit
    When the object flow stores a row for the same unit again
    Then spice_object still holds the first row, unchanged
