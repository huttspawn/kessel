# Generated from FR-KESSEL-038 (revision 12). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) and the 8.0 PTS install (~/swtor-pts/Assets) on 2026-12-04;
# live version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121;
# PTS version.txt: apesVersion=2676.25.0, codeChangelist=1079511, dbVersion=20250326000554.
Feature: Every load checks itself against the client's registers and records what it did not read

  @criterion-01a2a4a9-5ebe-731f-9b6f-bbb9fd67560d
  # crate: the kessel app
  Scenario: Objects that go missing between builds are noticed
    Given a store that holds a live build, and a later live build that lacks one of its objects
    When kessel's agent runs kessel load on the later build
    Then the command prints, for that object's kind, the earlier build's count as expected, the later one's as found and 1 as missing
