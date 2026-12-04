# Generated from FR-KESSEL-027 (revision 7). Do not hand-edit.
Feature: Spice keeps the raw bytes of every unit it decodes once, by content, in a byte store on disk

  @criterion-01a24289-b5b7-76c3-9cef-f76e43381c39
  # crate: kessel-spice
  Scenario: Identical unit bytes are stored once
    Given two units whose bytes are identical
    When both are written to the byte store
    Then the byte store holds one copy of those bytes

  @criterion-01a24289-b5b7-76c3-9cef-f7715bdc6afa
  # crate: kessel-spice
  Scenario: The byte store holds unit bytes compressed
    Given a unit written to the byte store
    When its stored copy is read without decompressing it
    Then the stored copy is compressed and decompresses to the unit's bytes

  @criterion-01a2428e-7558-78e1-9e94-a7d7a473896d
  # crate: kessel-spice
  Scenario: A unit's file is found by its hash under the store root
    Given kessel's byte store root set to a directory
    When a unit is written to the byte store
    Then its bytes are at <root>/<first two hex digits of its sha256>/<its sha256>.zst
