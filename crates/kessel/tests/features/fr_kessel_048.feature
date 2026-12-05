# Generated from FR-KESSEL-048 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-05;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: The producer tells every other format the client ships by its bytes

  @criterion-01a242e5-434f-7eb0-aee1-2c454e761b6a
  # crate: the kessel app
  Scenario: A file whose bytes start 18 00 00 00 and carry AREA_DAT_BINARY_FORMAT_ from byte 4 is one unit of kind area.
    Given an area.dat file from the live install, whose decompressed bytes start 18 00 00 00 and carry AREA_DAT_BINARY_FORMAT_ from byte 4
    When the producer tells its kind
    Then it is one unit of kind area

  @criterion-01a242e5-434f-7eb0-aee1-2c5c83027348
  # crate: the kessel app
  Scenario: A file whose bytes start 18 00 00 00 and carry ROOM_DAT_BINARY_FORMAT_ from byte 4 is one unit of kind room.
    Given a room .dat file from the live install, whose decompressed bytes start 18 00 00 00 and carry ROOM_DAT_BINARY_FORMAT_ from byte 4
    When the producer tells its kind
    Then it is one unit of kind room

  @criterion-01a242e5-434f-7eb0-aee1-2c62424991d4
  # crate: the kessel app
  Scenario: A file whose bytes start FF FE 3C 00 is one unit of kind xml.
    Given an .epp file from the live install, whose decompressed bytes start FF FE 3C 00
    When the producer tells its kind
    Then it is one unit of kind xml

  @criterion-01a242e5-434f-7eb0-aee1-2c7db7f12122
  # crate: the kessel app
  Scenario: A file whose bytes start FACE is one unit of kind facefx.
    Given an .fxe file from the live install, whose decompressed bytes start FACE
    When the producer tells its kind
    Then it is one unit of kind facefx

  @criterion-01a242e5-434f-7eb0-aee1-2c857e5a46bd
  # crate: the kessel app
  Scenario: A file whose bytes start SCPT is one unit of kind scpt.
    Given a compilednative script from the live install, whose decompressed bytes start SCPT
    When the producer tells its kind
    Then it is one unit of kind scpt

  @criterion-01a242e5-434f-7eb0-aee1-2c958f7c1031
  # crate: the kessel app
  Scenario: A file whose bytes start SDEF is one unit of kind sdef.
    Given scriptdef.list from the live install, whose decompressed bytes start SDEF
    When the producer tells its kind
    Then it is one unit of kind sdef

  @criterion-01a242e5-434f-7eb0-aee1-2ca93c397a3b
  # crate: the kessel app
  Scenario: A file whose bytes start 'DDS ' is one unit of kind dds.
    Given a .dds texture from the live install, whose decompressed bytes start 'DDS '
    When the producer tells its kind
    Then it is one unit of kind dds

  @criterion-01a242e5-434f-7eb0-aee1-2cbf08ac9488
  # crate: the kessel app
  Scenario: A file whose bytes start BKHD is one unit of kind bnk.
    Given a .bnk Wwise bank from the live install, whose decompressed bytes start BKHD
    When the producer tells its kind
    Then it is one unit of kind bnk

  @criterion-01a242e5-434f-7eb0-aee1-2cc1314fc17d
  # crate: the kessel app
  Scenario: A file whose bytes start RIFF and carry WAVE at byte 8 is one unit of kind wem.
    Given a streamed .wem from the live install, whose decompressed bytes start RIFF and carry WAVE at byte 8
    When the producer tells its kind
    Then it is one unit of kind wem

  @criterion-01a242e5-434f-7eb0-aee1-2cdadf302615
  # crate: the kessel app
  Scenario: A file whose bytes are a u64 count whose records of name, NUL, u64 size and u64 offset tile the file exactly, each record's offset at RIFF is one unit of kind acb.
    Given a voice-over .acb from the live install, whose decompressed bytes are a u64 count whose records of name, NUL, u64 size and u64 offset tile the file exactly, each record's offset at RIFF
    When the producer tells its kind
    Then it is one unit of kind acb

  @criterion-01a242e5-434f-7eb0-aee1-2ced26fe41b3
  # crate: the kessel app
  Scenario: A file whose bytes start GAWB is one unit of kind gr2.
    Given a .gr2 model from the live install, whose decompressed bytes start GAWB
    When the producer tells its kind
    Then it is one unit of kind gr2

  @criterion-01a242e5-434f-7eb0-aee1-2cf30957488d
  # crate: the kessel app
  Scenario: A file whose bytes start JAWB is one unit of kind jba.
    Given a .jba animation from the live install, whose decompressed bytes start JAWB
    When the producer tells its kind
    Then it is one unit of kind jba

  @criterion-01a242e5-434f-7eb0-aee1-2d0f0504ddd0
  # crate: the kessel app
  Scenario: A file whose bytes start MAWB is one unit of kind mph.
    Given a .mph rig from the live install, whose decompressed bytes start MAWB
    When the producer tells its kind
    Then it is one unit of kind mph

  @criterion-01a242e5-434f-7eb0-aee1-2d141ab54021
  # crate: the kessel app
  Scenario: A file whose bytes start 'AMX ' is one unit of kind amx.
    Given an .amx file from the live install, whose decompressed bytes start 'AMX '
    When the producer tells its kind
    Then it is one unit of kind amx

  @criterion-01a242e5-434f-7eb0-aee1-2d295fde36a0
  # crate: the kessel app
  Scenario: A file whose bytes start OLCB is one unit of kind clo.
    Given a .clo cloth file from the live install, whose decompressed bytes start OLCB
    When the producer tells its kind
    Then it is one unit of kind clo

  @criterion-01a242e5-434f-7eb0-aee1-2d3a269d9762
  # crate: the kessel app
  Scenario: A file whose bytes start CWS gets its spice_file row and no unit.
    Given a Scaleform movie in swtor_main_gfx_assets_1.tor from the live install, whose decompressed bytes start CWS
    When the producer reads its archive
    Then it has its spice_file row and no unit

  @criterion-01a242e5-434f-7eb0-aee1-2d491b53a613
  # crate: the kessel app
  Scenario: A file a rev 6 kind tells keeps that kind and is not told again as a rev 7 kind.
    Given a file the rev 6 rules tell as a kind
    When the producer tells its kind
    Then it keeps that rev 6 kind

  @criterion-01a242e5-434f-7eb0-aee1-2d5e14563f11
  # crate: the kessel app
  Scenario: A file whose bytes match two rev 7 kinds takes the earlier in the form's order.
    Given a file whose bytes match two rev 7 kinds
    When the producer tells its kind
    Then it takes the kind that comes first in the order area, room, acb, xml, facefx, scpt, sdef, dds, bnk, wem, gr2, jba, mph, amx, clo

  @criterion-01a242e5-434f-7eb0-aee1-2d6c584565aa
  # crate: the kessel app
  Scenario: tutorial.starfighter_hangar_cosmetics_pane3.dds, a PNG under a .dds name, is not told as dds.
    Given gfx/tutorials/tutorial.starfighter_hangar_cosmetics_pane3.dds from the live install, whose bytes are a PNG
    When the producer tells its kind
    Then it is not a unit of kind dds and gets its spice_file row and nothing more

  @criterion-01a242e5-434f-7eb0-aee1-2d7d1c276bc8
  # crate: the kessel app
  Scenario: An .fxspec that ships as plain UTF-8 without a BOM is told as xml.
    Given an environments/manaan_main/dogfight_surface_ .fxspec from the live install, shipped as plain UTF-8
    When the producer tells its kind
    Then it is one unit of kind xml

  @criterion-01a242e9-9e05-7952-99a8-5a17134c178a
  # crate: the kessel app
  Scenario: An .acb whose u64 count begins 3C 00 is told as acb, not xml.
    Given a voice-over .acb from the live install whose u64 record count begins 3C 00
    When the producer tells its kind
    Then it is one unit of kind acb

  @criterion-01a242e9-9e05-7952-99a8-5a26cab3ab88
  # crate: the kessel app
  Scenario: metadata.bin gets its spice_file row and nothing more.
    Given an archive of the live install holding metadata.bin
    When the producer reads the archive
    Then metadata.bin has its spice_file row and no unit

  @criterion-01a242e9-9e05-7952-99a8-5a3d00db5aff
  # crate: the kessel app
  Scenario: groupmanifest.bin gets its spice_file row and nothing more.
    Given an archive of the live install holding groupmanifest.bin
    When the producer reads the archive
    Then groupmanifest.bin has its spice_file row and no unit
