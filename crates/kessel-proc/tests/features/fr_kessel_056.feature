# Generated from FR-KESSEL-056 (revision 5). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_xml decodes every XML document to its elements, attributes and text

  @criterion-01a242e5-4514-7ef2-8288-22b507779cf5
  # crate: kessel-proc (its xml module)
  Scenario: Each element of an XML document is a spice_node with tag element whose class id is the label id of its name.
    Given a .tex file from the live install, whose root element is TextureObject
    When read_xml decodes it
    Then its root is a spice_node with tag element whose class id is the FNV-1a 64 of "xml:TextureObject"

  @criterion-01a242e5-4514-7ef2-8288-22c34dd75e44
  # crate: kessel-proc (its xml module)
  Scenario: Each attribute of an element is a fact of that element whose value is its text.
    Given a .epp file from the live install whose elements carry attributes
    When read_xml decodes it
    Then each attribute is a fact of its element, its value the attribute's text

  @criterion-01a242e5-4514-7ef2-8288-22d7625d0caf
  # crate: kessel-proc (its xml module)
  Scenario: An element's child elements and text are facts of that element in document order.
    Given a .mat file from the live install
    When read_xml decodes it
    Then each element's child elements and text are its facts, in the order the document gives them

  @criterion-01a242e5-4514-7ef2-8288-22e48f8875fa
  # crate: kessel-proc (its xml module)
  Scenario: A UTF-16-LE document with the BOM FF FE decodes to its elements.
    Given an .epp file from the live install, which begins FF FE 3C 00
    When read_xml decodes it
    Then its root is an element node for Appearance

  @criterion-01a242e5-4514-7ef2-8288-22f87b42ce9c
  # crate: kessel-proc (its xml module)
  Scenario: An .fxspec shipped as plain UTF-8 decodes to its elements.
    Given an environments/manaan_main/dogfight_surface_ .fxspec from the live install, shipped as plain UTF-8
    When read_xml decodes it
    Then its root is an element node for nodeWClasses
