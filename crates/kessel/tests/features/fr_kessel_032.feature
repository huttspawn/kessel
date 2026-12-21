# Generated from FR-KESSEL-032 (revision 13). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Each distinct decoded tree is stored once as nodes and facts, and each distinct value once

  @criterion-01a2433c-fab1-7192-a291-fd4f5219f4b6
  # crate: the kessel app (the flow documents), with kessel-proc's actions
  Scenario: A failed decode names no tree
    Given synthetic object bytes whose field stream cannot be decoded, in a bucket of a test archive
    When kessel's agent loads it
    Then its spice_unit and spice_object rows hold tree as the empty text
