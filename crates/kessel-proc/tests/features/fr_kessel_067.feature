# Generated from FR-KESSEL-067 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_amx decodes an animation list to a record per animation

  @criterion-01a242e5-48ba-7212-a377-a8a2a237ddaa
  # crate: kessel-proc (its amx module)
  Scenario: Each animation an AMX lists is a record of its name and its pose list index.
    Given an .amx file from the live install
    When read_amx decodes it
    Then its tree holds a record per animation, each with its name and its pose list index
