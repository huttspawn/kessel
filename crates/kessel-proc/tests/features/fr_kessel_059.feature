# Generated from FR-KESSEL-059 (revision 7). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_sdef records each scriptdef.list record in spice_script_listed

  @criterion-01a242e5-460c-79e1-b1a9-845d3170881e
  # crate: kessel-proc (its sdef module)
  Scenario: Each scriptdef.list record is recorded in spice_script_listed with its id read big-endian, its flag and its hash.
    Given the live install's scriptdef.list
    When read_sdef reads it
    Then spice_script_listed holds each record's id, read big-endian, its flag and its hash

  @criterion-01a242e5-460c-79e1-b1a9-8464c885ef10
  # crate: kessel-proc (its sdef module)
  Scenario: A hash in the short form CA + u24 is read as a 24-bit value.
    Given the live install's scriptdef.list, holding records whose hash is written CA + u24
    When read_sdef reads it
    Then each such record's hash is the 24-bit value that follows CA

  @criterion-01a242e5-460c-79e1-b1a9-8475e4ae202c
  # crate: kessel-proc (its sdef module)
  Scenario: An id listed with flag 0 and with flag 1 has a row for each.
    Given the live install's scriptdef.list
    When read_sdef reads it
    Then each id has one spice_script_listed row with flag 0 and one with flag 1

  @criterion-01a242e5-460c-79e1-b1a9-848591d50053
  # crate: kessel-proc (its sdef module)
  Scenario: read_sdef ends at the trailing 0xD3 and records no record from it.
    Given the live install's scriptdef.list
    When read_sdef reads it
    Then the last row recorded is the record before the trailing 0xD3

  @criterion-01a242e9-a1ec-7860-8161-6c785201c21d
  # crate: kessel-proc (its sdef module)
  Scenario: An sdef unit gives its rows and no tree.
    Given the live install's scriptdef.list
    When read_sdef reads it
    Then spice_script_listed holds its rows and its spice_unit has no tree

  @criterion-01a243d1-d924-7601-95a1-ca1eaf2caafa
  # crate: kessel-proc (its sdef module)
  Scenario: read_sdef reads past the GOM-number count after the version
    Given the live install's scriptdef.list, whose version 02 00 05 00 is followed by the count C9 09 58
    When read_sdef reads it
    Then the first row recorded is the first record after that count
