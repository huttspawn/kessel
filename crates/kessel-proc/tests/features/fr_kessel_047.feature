# Generated from FR-KESSEL-047 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Slots outside the GOM are labels and values carry a tag no other format shares

  @criterion-01a242e5-42a3-70f1-a64d-9eff4d5f0cc7
  # crate: kessel-proc (its bnk module)
  Scenario: A binary slot's fact has as its field the FNV-1a 64 of "<kind>:<name>" of its slot name.
    Given a Wwise bank from the live install
    When read_bnk decodes it
    Then each fact of its tree has as its field the FNV-1a 64 of "bnk:<slot name>"

  @criterion-01a242e5-42a3-70f1-a64d-9f094890f8ae
  # crate: kessel-proc (its bnk module)
  Scenario: With its tree, a processor gives the label of each binary slot it fills: of the kind, holding the name, with status kessel.
    Given a Wwise bank from the live install
    When read_bnk decodes it
    Then it gives, with the tree, a label for each slot it filled, of bnk, with the slot's name and status kessel

  @criterion-01a242e5-42a3-70f1-a64d-9f17714b4d2c
  # crate: kessel-proc (its xml module)
  Scenario: An XML attribute's fact has as its field the FNV-1a 64 of "xml:<attribute name>".
    Given an XML document from the live install
    When read_xml decodes it
    Then each attribute's fact has as its field the FNV-1a 64 of "xml:" followed by the attribute's name

  @criterion-01a242e5-42a3-70f1-a64d-9f2865db6c0a
  # crate: kessel-proc (its xml module)
  Scenario: A text scalar in a format with no type numbers is a spice_value with tag 0x100.
    Given an XML document from the live install
    When read_xml decodes it
    Then each attribute's value is a spice_value with tag 0x100

  @criterion-01a242e5-42a3-70f1-a64d-9f349cb09854
  # crate: kessel-proc (its room module)
  Scenario: An unsigned value in a room record is a spice_value with tag 0x101.
    Given a room .dat from Hutta on the live install
    When read_room decodes it
    Then each instance record's u8_a is a spice_value with tag 0x101

  @criterion-01a242e5-42a3-70f1-a64d-9f4e29d5d300
  # crate: kessel-proc (its facefx module)
  Scenario: A signed value in FaceFX's 16-byte tail is a spice_value with tag 0x102.
    Given an .fxe file from the live install that reads to its last byte
    When read_facefx decodes it
    Then the -1 of its 16-byte tail (0, 0, 0, -1) is a spice_value with tag 0x102

  @criterion-01a242e5-42a3-70f1-a64d-9f56381c9891
  # crate: kessel-proc (its facefx module)
  Scenario: A real value in a FaceFX start time is a spice_value with tag 0x103.
    Given an .fxe file from the live install that reads to its last byte
    When read_facefx decodes it
    Then each animation's start time is a spice_value with tag 0x103

  @criterion-01a242e5-42a3-70f1-a64d-9f6a17dd521e
  # crate: kessel-proc (its room module)
  Scenario: A room blob property (type 9) is a spice_value with tag 0x209 whose text is the sha256 of the blob.
    Given a room .dat from the live install holding a terrain heightmap instance, whose heightmap property (key a3ab26ae) is a blob
    When read_room decodes it
    Then the heightmap property's value is a spice_value with tag 0x209 whose text is the sha256 of the blob

  @criterion-01a242e5-42a3-70f1-a64d-9f790bddacc6
  # crate: kessel-proc (its room module)
  Scenario: The byte store keeps the blob a 0x209 value names.
    Given a decoded room .dat from the live install holding a terrain heightmap blob
    When the agent reads the byte store at the sha256 the blob's 0x209 value holds in text
    Then the byte store gives the blob's bytes

  @criterion-01a242e9-9db5-71e0-bd22-c157b802a5a6
  # crate: kessel-proc (its xml module)
  Scenario: With its tree, read_xml gives the label of each element and attribute name it fills: of xml, holding the name, with status client.
    Given a .tex file from the live install, whose root element is TextureObject
    When read_xml decodes it
    Then it gives, with the tree, a label of xml named TextureObject with status client
