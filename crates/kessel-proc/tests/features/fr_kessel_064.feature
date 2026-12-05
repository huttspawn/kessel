# Generated from FR-KESSEL-064 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_gr2 decodes a model to its header, meshes and names, and keeps its geometry as buffers

  @criterion-01a242e5-47b1-7381-838e-c3b460085eda
  # crate: kessel-proc (its gr2 module)
  Scenario: A model's header is a record of its tree.
    Given a GAWB model from the live install
    When read_gr2 decodes it
    Then its tree holds its header as a record, with version 5 minor 3

  @criterion-01a242e5-47b1-7381-838e-c3c728c9204e
  # crate: kessel-proc (its gr2 module)
  Scenario: Each mesh of a model is a record of its vertex flags, vertex count, index count and pieces.
    Given a GAWB model from the live install
    When read_gr2 decodes it
    Then each mesh is a record holding its vertex flags, its vertex count, its index count and its pieces

  @criterion-01a242e5-47b1-7381-838e-c3d18f8cb5b6
  # crate: kessel-proc (its gr2 module)
  Scenario: A model's material names and bone names are facts of its tree.
    Given a skinned GAWB model from the live install
    When read_gr2 decodes it
    Then its tree holds its material names and its bone names

  @criterion-01a242e5-47b1-7381-838e-c3e1cb010dbc
  # crate: kessel-proc (its gr2 module)
  Scenario: A model's vertex and index buffers are buffers: their offsets and sizes are facts.
    Given a GAWB model from the live install
    When read_gr2 decodes it
    Then each mesh's vertex buffer and index buffer have their offset and size as facts

  @criterion-01a242e9-a3af-7a50-bfb9-8c40c3796b24
  # crate: kessel-proc (its gr2 module)
  Scenario: A collidable model's BNRY collision blob is a buffer whose offset and size are facts of its tree.
    Given a GAWB model from the live install with a generated_collision mesh
    When read_gr2 decodes it
    Then its tree holds the BNRY blob's offset and size as facts

  @criterion-01a242e9-a3af-7a50-bfb9-8c557e0d1e88
  # crate: kessel-proc (its gr2 module)
  Scenario: A model's tail boxes are facts of its tree.
    Given a GAWB model from the live install
    When read_gr2 decodes it
    Then its tree holds each f32[6] box of its tail

  @criterion-01a242e9-a3af-7a50-bfb9-8c681358c0d9
  # crate: kessel-proc (its gr2 module)
  Scenario: A model's EGCD footer is a record of its tree.
    Given a GAWB model from the live install
    When read_gr2 decodes it
    Then its tree holds its EGCD footer as a record with its version and tail offset

  @criterion-01a242e9-a3af-7a50-bfb9-8c716c2e60db
  # crate: kessel-proc (its gr2 module)
  Scenario: A model with no collision mesh has no BNRY blob in its tree.
    Given a GAWB model from the live install whose tail BNRY length is 0
    When read_gr2 decodes it
    Then its tree holds no BNRY blob
