# Generated from FR-KESSEL-057 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_facefx decodes a FaceFX file to its tables, animations and curves

  @criterion-01a242e5-4568-7b23-a12b-b34b4ddc33ff
  # crate: kessel-proc (its facefx module)
  Scenario: A FaceFX file's header, class table and name table are records of its tree.
    Given an .fxe file from the live install
    When read_facefx decodes it
    Then its tree holds its header, its class table and its name table as records

  @criterion-01a242e5-4568-7b23-a12b-b3502b1dde22
  # crate: kessel-proc (its facefx module)
  Scenario: Each animation group of a FaceFX file is a record holding its animations.
    Given an .fxe file from the live install
    When read_facefx decodes it
    Then each animation group is a record holding a record per animation

  @criterion-01a242e5-4568-7b23-a12b-b36abf6c9474
  # crate: kessel-proc (its facefx module)
  Scenario: Each curve of an animation is a record with its key count.
    Given an .fxe file from the live install
    When read_facefx decodes it
    Then each curve of each animation is a record holding its key count

  @criterion-01a242e5-4568-7b23-a12b-b37581855544
  # crate: kessel-proc (its facefx module)
  Scenario: A FaceFX file's key pool is a buffer whose offset and size are facts of its tree.
    Given an .fxe file from the live install
    When read_facefx decodes it
    Then its key pool's offset and size are facts of its tree

  @criterion-01a242e5-4568-7b23-a12b-b386e6e56bd8
  # crate: kessel-proc (its facefx module)
  Scenario: A FaceFX file the proven layout does not read to its end is recorded with the bytes it did not read.
    Given one of the live install's FaceFX files that fail on a name index
    When read_facefx decodes it
    Then spice_decode records its bytes unread
