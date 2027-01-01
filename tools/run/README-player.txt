open-lords2
===========

An open reimplementation of the engine of Lords of the Realm II (Sierra /
Impressions, 1996). This download is the engine only: it contains none of the
original game's art, sound, music, films or data.

You need your own copy
----------------------

Install Lords of the Realm II first (GOG's edition works; with a Mac, see
"On a Mac" below). open-lords2 reads that folder and never writes to it. It looks, in order, at:

  1. a folder given on the command line: l2-game.exe "D:\Games\Lords of the Realm II"
  2. the LORDS2_DIR environment variable
  3. the folder it found last time
  4. its own folder, and the folder above it (on Linux: the AppImage's;
     on a Mac: the folder the app is in)
  5. the GOG install recorded in the registry
  6. C:\GOG Games\Lords of the Realm II, GOG Galaxy's and Steam's game folders,
     C:\SIERRA\LORDS2; on Linux, Steam's, Heroic's and Lutris's folders
  7. otherwise it asks you to choose the folder
     (Linux: through zenity or kdialog; with neither installed, a window
     says how to start it with the folder)

A folder counts if it holds L2_maps.dat and Lords2.exe (or L2.eng).

Where your files go
-------------------

Saves, settings (prefs.ini) and crash reports (crash-<date>-<time>.log) are in

  %APPDATA%\open-lords2\saves            on Windows
  ~/.local/share/open-lords2/saves       on Linux
  ~/Library/Application Support/open-lords2/saves    on a Mac

Set LORDS2_SAVES to put them elsewhere. If the game stops unexpectedly, the
crash report there is what to attach to a bug report.

Saves from the original game
----------------------------

The load list also shows the .sav files in the original's folder, marked
"Original". They are never changed; saving writes a new save of ours.

New versions
------------

When a newer version is out, a box under the main menu says so. Press Update:
the game downloads it, checks it, and opens again as the new version. Your
saves and settings stay. If the new version ends with an error before it
shows, the old one comes back. If the game cannot change its own folder, the
download goes to your Downloads folder: press Show me and install it from
there. PRIVACY.txt says how to turn this off.

Community maps
--------------

On the Custom game page, press Import and pick .l2map files, or a map
pack's L2_maps.dat (from the folder you unpacked the pack into). Open a
.rar or .zip first. Imported maps are copied into the maps folder beside
saves and appear in the map list straight away. To remove one, delete its
file there.

Keys
----

  Alt+Enter   switch between full screen (the default) and a window
  F5          in a window: snap it to a whole multiple of 640 x 480
  Ctrl+D      show or hide our debug overlay
  W A S D     scroll the campaign map (Options > Enhanced turns it off)

Everything else is the original's controls; its manual applies.

Multiplayer
-----------

Multiple players opens the lobby: Host a game, or Join a game.

  Host     pick your shield and the map, press Start. The room shows a
           six-character code; tell it to your friends. Start game lights up
           once everyone has pressed I'm ready.
  Join     type the code your host gave you and press Join, then I'm ready.

Codes go through our join-code service, which only pairs the two
connections; no ports to open. Without it, "use an address instead" on the
join page takes the host's address (TCP port 4712 by default; the game asks
the host's router to open it, or forward it by hand). --relay host:port or
LORDS2_RELAY picks another service; PRIVACY.txt says what it sees and how
to turn it off.

Both players need the same build of this engine and their own copy of the game.

Command line
------------

  l2-game [<game folder>] [--mods <dir>] [--no-sound]
          [--host [port] | --join <addr|code>] [--relay <host:port>]
          [--players <n>] [--name <text>] [--shield <1-5>]

  --host opens the lobby hosting at once; --join opens it joining that host,
  by address or by code. With --players, a host presses Start when that many
  seats are ready and a joiner presses Ready at once, so a shortcut can carry
  a friend straight in.

On Linux the AppImage takes the same arguments:

  ./Open-Lords2-<build>-x86_64.AppImage "/path/to/Lords of the Realm II"

It finds Steam's, Heroic's and Lutris's default folders by itself and
asks for the folder otherwise (through kdialog or zenity).

On a Mac
--------

The original is sold for Windows only. Install it on a Windows computer and
copy its whole folder to your home folder on the Mac. GOG puts it in
C:\GOG Games\Lords of the Realm II; in Steam, right-click the game > Manage >
Browse local files.

  1. Drag open-lords2 onto Applications, then open it from there.
  2. macOS refuses an app that no Apple developer signed. Press Done (not
     Move to Trash), open System Settings > Privacy & Security (System
     Preferences > Security & Privacy before macOS 13), find the line about
     open-lords2 and press Open Anyway. macOS asks once more, and for your
     Mac password.
  3. open-lords2 asks once for the folder you copied, and remembers it. If
     macOS asks whether open-lords2 may access a folder, press Allow.

To see your saves, choose Go > Go to Folder in Finder and paste
~/Library/Application Support/open-lords2/saves

LICENSE.txt, NOTICE.txt and PRIVACY.txt are inside the app: right-click
open-lords2 > Show Package Contents > Contents > Resources.

From Terminal the app takes the same arguments:

  /Applications/open-lords2.app/Contents/MacOS/l2-game "/path/to/Lords of the Realm II"

Licence
-------

MIT; see LICENSE. See NOTICE for the rights in the original game.
