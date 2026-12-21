# Generated from FR-KESSEL-032 (revision 12). Do not hand-edit.
Feature: Each distinct decoded tree is stored once as nodes and facts, and each distinct value once

  @criterion-01a2433c-fab1-7192-a291-fd4f5219f4b6
  # crate: the kessel app (the flow documents), with kessel-proc's actions
  Scenario: A failed decode names no tree
    Given synthetic object bytes whose field stream cannot be decoded
    When the object flow stores the decode
    Then its spice_unit and spice_object rows hold tree as the empty text
