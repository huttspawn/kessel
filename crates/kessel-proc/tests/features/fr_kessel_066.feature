# Generated from FR-KESSEL-066 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_mph decodes a morpheme network's rig

  @criterion-01a242e5-4858-7e23-b6a1-38509076b9d3
  # crate: kessel-proc (its mph module)
  Scenario: A rig's bone count, read at 0x58, is a fact of its tree.
    Given a .mph rig from the live install
    When read_mph decodes it
    Then its rig record holds the bone count read at 0x58

  @criterion-01a242e5-4858-7e23-b6a1-38672d3578ec
  # crate: kessel-proc (its mph module)
  Scenario: Each bone's parent, from the parent table at 0x68, is a fact.
    Given a .mph rig from the live install
    When read_mph decodes it
    Then its tree holds each bone's parent from the table at 0x68

  @criterion-01a242e5-4858-7e23-b6a1-387ac8141eb9
  # crate: kessel-proc (its mph module)
  Scenario: A rig's bone names are facts, the first CharacterWorldSpaceTM.
    Given a .mph rig from the live install
    When read_mph decodes it
    Then its tree holds its bone names, the first being CharacterWorldSpaceTM

  @criterion-01a242e5-4858-7e23-b6a1-388a52270dcb
  # crate: kessel-proc (its mph module)
  Scenario: The bytes of a MAWB beyond its rig are recorded as bytes unread.
    Given a .mph rig from the live install
    When read_mph decodes it
    Then spice_decode records the bytes outside the rig as bytes unread
