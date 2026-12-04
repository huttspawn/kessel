# Generated from FR-KESSEL-033 (revision 5). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Names and references resolve by join within the same build, never by copy

  @criterion-01a24289-b786-7682-9a6c-c004ae9ac21d
  # crate: kessel-proc
  Scenario: Text is never copied into facts
    Given an object holding a string ref
    When decode_stream decodes it
    Then its spice_value holds the ref's number and not the text it names
