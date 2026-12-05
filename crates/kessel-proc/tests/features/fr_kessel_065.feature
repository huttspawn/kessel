# Generated from FR-KESSEL-065 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_jba decodes an animation to its header, blocks, tracks and bone names, and keeps its keys as a buffer

  @criterion-01a242e5-4807-7672-a93d-449d71cc3c33
  # crate: kessel-proc (its jba module)
  Scenario: An animation's header is a record holding its length, fps, block count and track count.
    Given a .jba animation from the live install
    When read_jba decodes it
    Then its header record holds its length in seconds, its fps, its block count and its track count

  @criterion-01a242e5-4807-7672-a93d-44a1c6d38a8d
  # crate: kessel-proc (its jba module)
  Scenario: Each block of an animation is a record of its tree.
    Given a .jba animation from the live install
    When read_jba decodes it
    Then its tree holds a record per block of its block table

  @criterion-01a242e5-4807-7672-a93d-44bc06674dc3
  # crate: kessel-proc (its jba module)
  Scenario: Track records are read from align128(0x50 + 16 x block count) + 8.
    Given a .jba animation from the live install
    When read_jba decodes it
    Then its first track record is the one at align128(0x50 + 16 x its block count) + 8

  @criterion-01a242e5-4807-7672-a93d-44c9488a71f7
  # crate: kessel-proc (its jba module)
  Scenario: An animation with a bone-name table has its bone names as facts.
    Given one of the live install's .jba animations that end with a bone-name table
    When read_jba decodes it
    Then its tree holds each bone name of that table

  @criterion-01a242e5-4807-7672-a93d-44dfd814dbeb
  # crate: kessel-proc (its jba module)
  Scenario: An animation's key data is a buffer whose offset and size are facts of its tree.
    Given a .jba animation from the live install
    When read_jba decodes it
    Then its key data's offset and size are facts of its tree
