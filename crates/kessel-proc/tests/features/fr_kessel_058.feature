# Generated from FR-KESSEL-058 (revision 5). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_scpt decodes a compiled script to its header and keeps its body as a buffer

  @criterion-01a242e5-45bb-7070-ab9f-828406274d99
  # crate: kessel-proc (its scpt module)
  Scenario: A script's 37-byte header is a record holding its numeric file id, read little-endian from bytes 16-23, and its body size, read as a u24 little-endian from bytes 33-35.
    Given a compilednative script from the live install
    When read_scpt decodes it
    Then its header record holds the file id from bytes 16-23 read little-endian and the body size from bytes 33-35

  @criterion-01a242e5-45bb-7070-ab9f-829f988ceba0
  # crate: kessel-proc (its scpt module)
  Scenario: A script body read from the byte store with the keystream reapplied, each byte XOR ((0x43 + 11 x its index) mod 256), is native x86-64 machine code.
    Given a decoded compilednative script from the live install
    When the agent reads its body buffer from the byte store and reapplies the keystream
    Then the result is native x86-64 machine code

  @criterion-01a242e5-45bb-7070-ab9f-82a873afef30
  # crate: kessel-proc (its scpt module)
  Scenario: A script's body is a buffer whose offset 37 and u24 size are facts of its tree.
    Given a compilednative script from the live install
    When read_scpt decodes it
    Then its tree holds the body's offset 37 and the size its header's bytes 33-35 give as facts

  @criterion-01a242e9-a196-7603-a4b1-376577c39e10
  # crate: kessel-proc (its scpt module)
  Scenario: No decrypted copy of a script body is kept.
    Given a compilednative script from the live install
    When read_scpt decodes it
    Then neither spice nor the byte store holds the decrypted body
