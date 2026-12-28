# Third-party notices

`deck/plug_game.rs` is in part a port of VISE (https://github.com/letilav0/VISE), and the
withdrawal in `game/wallet.rs` follows its `core/src/cash.cpp`:

MIT License

Copyright (c) 2026 letilav0

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## OpenSix (deck/aircraft.rs, deck/aircraft_game.rs)

How the title's list of an archive is laid out, how an entry is added to it or
led elsewhere, and the two places in the title's code where that is done follow
`plugins/larp/larp_addons.cpp` and `plugins/larp/larp_redirects.cpp` of OpenSix,
https://github.com/mybugga/OpenSix, GNU General Public License v3.0. The code
here was written anew in Rust. Aircraft files (`*.vda`) are made with OpenSix's
command line.

## Aircraft models (in the files *.vda, not part of this source)

"AH-64 Helicopter" by Arion Digital, https://sketchfab.com/3d-models/ah-64-helicopter-56f54d3865d247c78b49c2b47454da86,
Creative Commons Attribution 4.0 (https://creativecommons.org/licenses/by/4.0/).
Changed: cockpit, blades, missiles, pods and all painting made anew, levelled,
split onto the game's joints, three paints, a lighter model for the distance.

"F-22 Raptor - Fighter Jet - Free" by bohmerang (Sketchfab), Creative Commons
Attribution-NonCommercial-ShareAlike 4.0
(https://creativecommons.org/licenses/by-nc-sa/4.0/). For the player's own use:
a file with it is not given out with ViceDeck. Changed: scaled, split onto the
game's joints, one texture sheet.
