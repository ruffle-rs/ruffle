package {
    import flash.display.MovieClip;
    import flash.media.Sound;
    import flash.utils.ByteArray;
    import flash.utils.Endian;

    public class Test extends MovieClip {
        public function Test() {
            // Synthetic 880 Hz, 44.1 kHz stereo MP3 (no game assets).
            var hex:String = "fffb5064000001870953bd30200c00000d20a000010b3cab40d9c68000000034830000000020a891202f5ebd7af5ff458662" +
                "583702604c4727afb8200802071c5c1f7e2039c1fe200420e3bbf94f3fca79fe53dfd00082610618400237168b4acbd804c4" +
                "e28303365ac190848500c310430d0e063038205a6cb70c7a0a76411d02f7c27a3b861bf11a2447a8e1ff1dc30c25c488f5ff" +
                "c7a99178bc625dfff2e99178bc8974bbfc1a0a82a223dff055c685dd8650e8603a048604a23060ba1a461b6094613e34c64d" +
                "24147bdea3e65043fffb5264108ff1cf0b460779e00000000d20e00001068427100e7f464000003480000004ca44318601e0" +
                "106056068180460200507317f2f3afffffffd5bfdeb6f518ebc69eac39148c01a0044d7621dc02628f0a62b0aa2b7b6154b5" +
                "96f4e9a6b71a99fe334b30dbbb4e5ad490f6fb698cffd6eb3d2602383bca54c35002600d802c6b9c90c20f8c34259b4267ac" +
                "10ba68cf6eeda25aec8da5fefe249f64fedd71eef62162bff21bab4ebfd7eaec14642cead16b4914600a002a6a1a10440f4a" +
                "3409bd91515b1c976c4b5bdd62ae1d532cfffb5264300ff1cc2b4403fa129000000d2000000105e825120e7f464000003480" +
                "000004fda85bffaacfff94a1fc7f771e932df5939976a004c01b0080d6cf28940f08682b368168ec60dbbfd3cc6f5147d3b9" +
                "b8c8b6bf8aaf2a1efbbb71410001892092603c5b8f18ea62ca5ca58c601001e7e7cec8100daa4a059ebc3d8853d17e8669ea" +
                "56fd2ea2bd1eeff6b7f5edee4a90001012000205d500d327d69733394c530034018344ac90d050104972eb456d5e15bc5dfa" +
                "ebd8469dba7fb2bbbfa91fffafe7bff7aaaf119db8a97ab0c5cafffb52645200f18c09c4039fd19000000d20000001066423" +
                "1740f3c280000034800000043006002d357f8c883b80c48332581a7479e6eaa974d754fa2d8de63ef723dda5aa8b7ac85916" +
                "d965806912013426a815326c9187392a94c01c060fa8e3cc140d49f2fd4eda195af5d4db005df5a2b77d3becff6fb3ffd5a7" +
                "a8e8fa03395f4322aee403180200159a56c6211ca0681cd362d3a3fbbfff7663bbbfb77fcfeeb3d9e4a8bddfeb7a804cf776" +
                "5025da8493004402e3498ccdb392090a5a74567af6fbbd4dc9ff4537f22a5a9ffd6dfbfffb52647605f19a094550fcf90000" +
                "000d20000001066c23100e7f464000003480000004fa76d746301181000b7a62aee2ff180200189a4106b71c60a854d362d3" +
                "a3c57abfd5e98b77fc653fd4c57f6fa2c5d7feeb3c26b9ec178931400033007404c35bbd22b3c240304b067e65c003ab9c6b" +
                "8e29ec63a859c6ab0b0fdad78aee82c9ce3b8a71723bb3f55e86191af16b5bca65b9181bc1099685078c0010018c0220184d" +
                "98a55f0f8190712572ef456fa98b476babf4bf63ad9948ba27732db16e87a1cf4971e8202dd04e61d09562a9fffb52649908" +
                "f17e08c5b8fcf10000000d20000001056023120aff464000003480000004429ea5cf8a306920835a78824c414d0000cfc7f1" +
                "953213043425001000c5c53001800d300ac0763719d9573fe880c652b9c58b5e612d3fa708bec32d7399dcbe34be532898a5" +
                "3b38b9f7fa79a52a319e450ff29e5b41c253f8c6360289da28b89ccce1416fb8eaab4a3045024101000a5ca3001400c300a0" +
                "07b36ea1a263f4940c59305c68cf4a8c6734cca99991b2a26dd243e5b99aeebd6ec6cf47bd5d088519acb735b2f2ab4c92ad" +
                "d5ed2efffb5264c20ff16d0944839fd19000000d20000001053c2312007f42c0000034800000048f654d68f824ab45fde58d" +
                "3321352e803024000300260502a601881286f4fbd5e6046805c6008000686ccb61eb314f5247fc99f90fbe8591e5c745d41e" +
                "e65a9117fbbd6e8d295efc180edd7bbf79575faf58b8e40dd59641479290d6d9ccba0002ed76ad90053cad89c58c50d0cf8e" +
                "996c2561cb38825398a45322ec38914cfd4acb5ed7dfb50c3130e10035125ce9639213815bd22def650d31b99650dc82de3b" +
                "28665972cda57b742d3a3fc6fffb5264ec8ef1ec08c3839fd20000000d2000000109a47f0c2fe84a40000034800000049863" +
                "a8f5a81ad7640010ac77ee81fc7f2312cdd2635e9fb525162bc3118bd9d3e7fff86187375e9f3c29e9fa00cbc3de8046067f" +
                "f8024c414d45332e313030aaaaaaaaaaaaaaaa7000001a8d45c351a0a0400000035873764694fdffa9dc5f1c7fd00ae473bf" +
                "e0780581ef401c90e3c0dc17035cec1aa61a864fc0343885c2f20ca932404b846f81870c02c1412041de0c168b52fc304062" +
                "50c542310fd4428a57fe39e4488291620447900ffffffb5264fc0ef2a4344293fa1a9000000d200000010a250f0a2fe84a50" +
                "00003480000004d8f9a974e19acf3d4c414d45332e3130305555555555555555555555555555555555555555555555555555" +
                "5555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555" +
                "5555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555" +
                "555555555555555555555555555555555555555555555555555555555555fffb5264ff80f2ae2ac203bf1a2200000d200000" +
                "01109cbb41b5bc00380000348280000455555555555555555555555555555555555555555555555555555555555555555555" +
                "5555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555" +
                "5555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555" +
                "555555555555555555555555555555555555555555555555555555555555555555555555555555fffb5264e000036d3654ee" +
                "66800400000d20c00000000001a41c0000200000348380000455555555555555555555555555555555555555555555555555" +
                "5555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555" +
                "5555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555" +
                "555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555";
            var mp3:ByteArray = new ByteArray();
            for (var i:int = 0; i < hex.length; i += 2) {
                mp3.writeByte(parseInt(hex.substr(i, 2), 16));
            }
            mp3.position = 0;
            var sound:Sound = new Sound();
            sound.loadCompressedDataFromByteArray(mp3, mp3.length);
            var whole:ByteArray = new ByteArray();
            var split:ByteArray = new ByteArray();
            split.endian = Endian.LITTLE_ENDIAN;
            split.writeByte(123);
            var total:Number = sound.extract(whole, 8192, 0);
            var first:Number = sound.extract(split, 4096, 0);
            var second:Number = sound.extract(split, 4096);
            trace("count: " + (total == 8192 && first == 4096 && second == 4096));
            trace("length/position: " + (whole.length == 65536 && whole.position == 65536 && split.length == 65537 && split.position == 65537));
            if (total != 8192 || first != 4096 || second != 4096 || whole.length != 65536 || whole.position != 65536 || split.length != 65537 || split.position != 65537) {
                trace("diagnostic: MP3 bytes=" + mp3.length + " sound bytesTotal=" + sound.bytesTotal + " duration ms=" + sound.length + " total=" + total + " first=" + first + " second=" + second + " whole len/pos=" + whole.length + "/" + whole.position + " split len/pos=" + split.length + "/" + split.position);
            }
            whole.position = 0;
            split.position = 0;
            trace("prefix: " + (split.readUnsignedByte() == 123));
            var equal:Boolean = true;
            var peak:Number = 0;
            while (whole.bytesAvailable >= 4 && split.bytesAvailable >= 4) {
                var a:Number = whole.readFloat();
                var b:Number = split.readFloat();
                if (a != b || !isFinite(a)) equal = false;
                peak = Math.max(peak, Math.abs(a));
            }
            trace("sequential/endian: " + (equal && whole.bytesAvailable == 0 && split.bytesAvailable == 0));
            trace("nonzero PCM: " + (peak > 0.01 && peak <= 1));
            if (!(peak > 0.01 && peak <= 1)) trace("diagnostic: PCM peak=" + peak);
            var eof:ByteArray = new ByteArray();
            trace("EOF: " + (sound.extract(eof, 8, 1000000) == 0 && eof.length == 0));
        }
    }
}
