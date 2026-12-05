# Generated from FR-KESSEL-060 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_dds decodes a texture to its headers and keeps its pixels as a buffer

  @criterion-01a242e5-4662-75f1-bbb4-1e8925dd34d0
  # crate: kessel-proc (its dds module)
  Scenario: A DDS texture's header is a record of its tree.
    Given a DXT5 texture from the live install
    When read_dds decodes it
    Then its tree holds its DDS header as a record

  @criterion-01a242e5-4662-75f1-bbb4-1e9e2f040eb6
  # crate: kessel-proc (its dds module)
  Scenario: A DDS texture with a DX10 header has that header as a record too.
    Given a BC7 texture with a DX10 header from the live install
    When read_dds decodes it
    Then its tree holds its DDS header and its DX10 header as records

  @criterion-01a242e5-4662-75f1-bbb4-1eacbe752e29
  # crate: kessel-proc (its dds module)
  Scenario: A DDS texture's pixel data is a buffer whose offset and size are facts of its tree.
    Given a DXT1 texture from the live install
    When read_dds decodes it
    Then its pixel data's offset and size are facts of its tree
