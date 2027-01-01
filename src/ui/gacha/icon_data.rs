//! 由 `assets/gacha_icons/` 生成：四星 / 五星角色与武器头像的内置映射。
//! 图标来源：Enka.Network（https://enka.network/ui/<icon>.png），已缩放为 96×96 PNG。

pub(super) fn embedded_icon(name: &str) -> Option<&'static [u8]> {
    match name {
        "UI_AvatarIcon_Aino" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Aino.png"
        )),
        "UI_AvatarIcon_Albedo" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Albedo.png"
        )),
        "UI_AvatarIcon_Alhatham" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Alhatham.png"
        )),
        "UI_AvatarIcon_Aloy" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Aloy.png"
        )),
        "UI_AvatarIcon_Alyosha" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Alyosha.png"
        )),
        "UI_AvatarIcon_Ambor" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Ambor.png"
        )),
        "UI_AvatarIcon_Anastasya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Anastasya.png"
        )),
        "UI_AvatarIcon_Arlecchino" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Arlecchino.png"
        )),
        "UI_AvatarIcon_Ayaka" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Ayaka.png"
        )),
        "UI_AvatarIcon_Ayato" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Ayato.png"
        )),
        "UI_AvatarIcon_Baizhuer" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Baizhuer.png"
        )),
        "UI_AvatarIcon_Barbara" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Barbara.png"
        )),
        "UI_AvatarIcon_Beidou" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Beidou.png"
        )),
        "UI_AvatarIcon_Bennett" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Bennett.png"
        )),
        "UI_AvatarIcon_Candace" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Candace.png"
        )),
        "UI_AvatarIcon_Charlotte" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Charlotte.png"
        )),
        "UI_AvatarIcon_Chasca" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Chasca.png"
        )),
        "UI_AvatarIcon_Chevreuse" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Chevreuse.png"
        )),
        "UI_AvatarIcon_Chiori" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Chiori.png"
        )),
        "UI_AvatarIcon_Chongyun" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Chongyun.png"
        )),
        "UI_AvatarIcon_Citlali" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Citlali.png"
        )),
        "UI_AvatarIcon_Clorinde" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Clorinde.png"
        )),
        "UI_AvatarIcon_Collei" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Collei.png"
        )),
        "UI_AvatarIcon_Columbina" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Columbina.png"
        )),
        "UI_AvatarIcon_Cyno" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Cyno.png"
        )),
        "UI_AvatarIcon_Dahlia" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Dahlia.png"
        )),
        "UI_AvatarIcon_Danica" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Danica.png"
        )),
        "UI_AvatarIcon_Dehya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Dehya.png"
        )),
        "UI_AvatarIcon_Diluc" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Diluc.png"
        )),
        "UI_AvatarIcon_Diona" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Diona.png"
        )),
        "UI_AvatarIcon_Dori" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Dori.png"
        )),
        "UI_AvatarIcon_Durin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Durin.png"
        )),
        "UI_AvatarIcon_Emilie" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Emilie.png"
        )),
        "UI_AvatarIcon_Escoffier" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Escoffier.png"
        )),
        "UI_AvatarIcon_Eula" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Eula.png"
        )),
        "UI_AvatarIcon_Faruzan" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Faruzan.png"
        )),
        "UI_AvatarIcon_Feiyan" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Feiyan.png"
        )),
        "UI_AvatarIcon_Fischl" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Fischl.png"
        )),
        "UI_AvatarIcon_Flins" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Flins.png"
        )),
        "UI_AvatarIcon_Freminet" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Freminet.png"
        )),
        "UI_AvatarIcon_Furina" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Furina.png"
        )),
        "UI_AvatarIcon_Gaming" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Gaming.png"
        )),
        "UI_AvatarIcon_Ganyu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Ganyu.png"
        )),
        "UI_AvatarIcon_Gorou" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Gorou.png"
        )),
        "UI_AvatarIcon_Heizo" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Heizo.png"
        )),
        "UI_AvatarIcon_Hutao" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Hutao.png"
        )),
        "UI_AvatarIcon_Iansan" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Iansan.png"
        )),
        "UI_AvatarIcon_Ifa" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Ifa.png"
        )),
        "UI_AvatarIcon_Illuga" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Illuga.png"
        )),
        "UI_AvatarIcon_Ineffa" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Ineffa.png"
        )),
        "UI_AvatarIcon_Itto" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Itto.png"
        )),
        "UI_AvatarIcon_Jahoda" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Jahoda.png"
        )),
        "UI_AvatarIcon_Kachina" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Kachina.png"
        )),
        "UI_AvatarIcon_Kaeya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Kaeya.png"
        )),
        "UI_AvatarIcon_Kaveh" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Kaveh.png"
        )),
        "UI_AvatarIcon_Kazuha" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Kazuha.png"
        )),
        "UI_AvatarIcon_Keqing" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Keqing.png"
        )),
        "UI_AvatarIcon_Kinich" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Kinich.png"
        )),
        "UI_AvatarIcon_Klee" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Klee.png"
        )),
        "UI_AvatarIcon_Kokomi" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Kokomi.png"
        )),
        "UI_AvatarIcon_Lanyan" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Lanyan.png"
        )),
        "UI_AvatarIcon_Lauma" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Lauma.png"
        )),
        "UI_AvatarIcon_Layla" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Layla.png"
        )),
        "UI_AvatarIcon_Linette" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Linette.png"
        )),
        "UI_AvatarIcon_Liney" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Liney.png"
        )),
        "UI_AvatarIcon_Linnea" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Linnea.png"
        )),
        "UI_AvatarIcon_Lisa" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Lisa.png"
        )),
        "UI_AvatarIcon_Liuyun" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Liuyun.png"
        )),
        "UI_AvatarIcon_Lohen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Lohen.png"
        )),
        "UI_AvatarIcon_MarionetteNew" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_MarionetteNew.png"
        )),
        "UI_AvatarIcon_Mavuika" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Mavuika.png"
        )),
        "UI_AvatarIcon_Mika" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Mika.png"
        )),
        "UI_AvatarIcon_Mitya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Mitya.png"
        )),
        "UI_AvatarIcon_Mizuki" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Mizuki.png"
        )),
        "UI_AvatarIcon_Momoka" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Momoka.png"
        )),
        "UI_AvatarIcon_Mona" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Mona.png"
        )),
        "UI_AvatarIcon_Mualani" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Mualani.png"
        )),
        "UI_AvatarIcon_Nahida" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Nahida.png"
        )),
        "UI_AvatarIcon_Navia" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Navia.png"
        )),
        "UI_AvatarIcon_Nefer" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Nefer.png"
        )),
        "UI_AvatarIcon_Neuvillette" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Neuvillette.png"
        )),
        "UI_AvatarIcon_Nicole" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Nicole.png"
        )),
        "UI_AvatarIcon_Nilou" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Nilou.png"
        )),
        "UI_AvatarIcon_Ningguang" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Ningguang.png"
        )),
        "UI_AvatarIcon_Noel" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Noel.png"
        )),
        "UI_AvatarIcon_Odette" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Odette.png"
        )),
        "UI_AvatarIcon_Olorun" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Olorun.png"
        )),
        "UI_AvatarIcon_Prune" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Prune.png"
        )),
        "UI_AvatarIcon_Qin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Qin.png"
        )),
        "UI_AvatarIcon_Qiqi" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Qiqi.png"
        )),
        "UI_AvatarIcon_Razor" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Razor.png"
        )),
        "UI_AvatarIcon_Rosaria" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Rosaria.png"
        )),
        "UI_AvatarIcon_Sara" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Sara.png"
        )),
        "UI_AvatarIcon_Sayu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Sayu.png"
        )),
        "UI_AvatarIcon_Sethos" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Sethos.png"
        )),
        "UI_AvatarIcon_Shenhe" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Shenhe.png"
        )),
        "UI_AvatarIcon_Shinobu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Shinobu.png"
        )),
        "UI_AvatarIcon_Shougun" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Shougun.png"
        )),
        "UI_AvatarIcon_Sigewinne" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Sigewinne.png"
        )),
        "UI_AvatarIcon_SkirkNew" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_SkirkNew.png"
        )),
        "UI_AvatarIcon_Sucrose" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Sucrose.png"
        )),
        "UI_AvatarIcon_Tartaglia" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Tartaglia.png"
        )),
        "UI_AvatarIcon_Tighnari" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Tighnari.png"
        )),
        "UI_AvatarIcon_Tohma" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Tohma.png"
        )),
        "UI_AvatarIcon_Valeriy" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Valeriy.png"
        )),
        "UI_AvatarIcon_Varesa" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Varesa.png"
        )),
        "UI_AvatarIcon_Varka" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Varka.png"
        )),
        "UI_AvatarIcon_Venti" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Venti.png"
        )),
        "UI_AvatarIcon_Vesna" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Vesna.png"
        )),
        "UI_AvatarIcon_Vodyanitsa" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Vodyanitsa.png"
        )),
        "UI_AvatarIcon_Wanderer" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Wanderer.png"
        )),
        "UI_AvatarIcon_Wriothesley" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Wriothesley.png"
        )),
        "UI_AvatarIcon_Xiangling" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Xiangling.png"
        )),
        "UI_AvatarIcon_Xiao" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Xiao.png"
        )),
        "UI_AvatarIcon_Xilonen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Xilonen.png"
        )),
        "UI_AvatarIcon_Xingqiu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Xingqiu.png"
        )),
        "UI_AvatarIcon_Xinyan" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Xinyan.png"
        )),
        "UI_AvatarIcon_Yae" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Yae.png"
        )),
        "UI_AvatarIcon_Yaoyao" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Yaoyao.png"
        )),
        "UI_AvatarIcon_Yelan" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Yelan.png"
        )),
        "UI_AvatarIcon_Yoimiya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Yoimiya.png"
        )),
        "UI_AvatarIcon_Yunjin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Yunjin.png"
        )),
        "UI_AvatarIcon_Zhongli" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Zhongli.png"
        )),
        "UI_AvatarIcon_Zibai" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_AvatarIcon_Zibai.png"
        )),
        "UI_EquipIcon_Bow_Alkonost" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Alkonost.png"
        )),
        "UI_EquipIcon_Bow_Amos" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Amos.png"
        )),
        "UI_EquipIcon_Bow_Arakalari" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Arakalari.png"
        )),
        "UI_EquipIcon_Bow_Arcdange" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Arcdange.png"
        )),
        "UI_EquipIcon_Bow_Arianna" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Arianna.png"
        )),
        "UI_EquipIcon_Bow_Ayus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Ayus.png"
        )),
        "UI_EquipIcon_Bow_Bakufu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Bakufu.png"
        )),
        "UI_EquipIcon_Bow_Blackrock" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Blackrock.png"
        )),
        "UI_EquipIcon_Bow_Dvalin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Dvalin.png"
        )),
        "UI_EquipIcon_Bow_ElegguaBow" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_ElegguaBow.png"
        )),
        "UI_EquipIcon_Bow_Exotic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Exotic.png"
        )),
        "UI_EquipIcon_Bow_Fallensun" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Fallensun.png"
        )),
        "UI_EquipIcon_Bow_Fin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Fin.png"
        )),
        "UI_EquipIcon_Bow_Fleurfair" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Fleurfair.png"
        )),
        "UI_EquipIcon_Bow_Fossil" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Fossil.png"
        )),
        "UI_EquipIcon_Bow_GlintstoneBow" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_GlintstoneBow.png"
        )),
        "UI_EquipIcon_Bow_Gurabad" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Gurabad.png"
        )),
        "UI_EquipIcon_Bow_Ibis" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Ibis.png"
        )),
        "UI_EquipIcon_Bow_Ilmarinen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Ilmarinen.png"
        )),
        "UI_EquipIcon_Bow_Isikhulu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Isikhulu.png"
        )),
        "UI_EquipIcon_Bow_Kirin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Kirin.png"
        )),
        "UI_EquipIcon_Bow_Maria" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Maria.png"
        )),
        "UI_EquipIcon_Bow_Mechanic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Mechanic.png"
        )),
        "UI_EquipIcon_Bow_Nachtblind" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Nachtblind.png"
        )),
        "UI_EquipIcon_Bow_Narukami" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Narukami.png"
        )),
        "UI_EquipIcon_Bow_Outlaw" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Outlaw.png"
        )),
        "UI_EquipIcon_Bow_Pledge" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Pledge.png"
        )),
        "UI_EquipIcon_Bow_Predator" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Predator.png"
        )),
        "UI_EquipIcon_Bow_Proto" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Proto.png"
        )),
        "UI_EquipIcon_Bow_Qoyllorsnova" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Qoyllorsnova.png"
        )),
        "UI_EquipIcon_Bow_Recluse" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Recluse.png"
        )),
        "UI_EquipIcon_Bow_ShatteredMirror" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_ShatteredMirror.png"
        )),
        "UI_EquipIcon_Bow_Stinger" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Stinger.png"
        )),
        "UI_EquipIcon_Bow_Theocrat" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Theocrat.png"
        )),
        "UI_EquipIcon_Bow_Troupe" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Troupe.png"
        )),
        "UI_EquipIcon_Bow_Ullr" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Ullr.png"
        )),
        "UI_EquipIcon_Bow_Ultimatum" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Ultimatum.png"
        )),
        "UI_EquipIcon_Bow_Umpakati" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Umpakati.png"
        )),
        "UI_EquipIcon_Bow_Viridescent" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Viridescent.png"
        )),
        "UI_EquipIcon_Bow_Vorpal" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Vorpal.png"
        )),
        "UI_EquipIcon_Bow_Widsith" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Widsith.png"
        )),
        "UI_EquipIcon_Bow_Windtalker" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Windtalker.png"
        )),
        "UI_EquipIcon_Bow_Worldbane" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Worldbane.png"
        )),
        "UI_EquipIcon_Bow_Zephyrus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Bow_Zephyrus.png"
        )),
        "UI_EquipIcon_Catalyst_Alaya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Alaya.png"
        )),
        "UI_EquipIcon_Catalyst_Arakalari" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Arakalari.png"
        )),
        "UI_EquipIcon_Catalyst_Ayus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Ayus.png"
        )),
        "UI_EquipIcon_Catalyst_Bakufu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Bakufu.png"
        )),
        "UI_EquipIcon_Catalyst_Blackrock" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Blackrock.png"
        )),
        "UI_EquipIcon_Catalyst_Bludnye" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Bludnye.png"
        )),
        "UI_EquipIcon_Catalyst_Brisingamen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Brisingamen.png"
        )),
        "UI_EquipIcon_Catalyst_Chernaya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Chernaya.png"
        )),
        "UI_EquipIcon_Catalyst_ConchSprayer" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_ConchSprayer.png"
        )),
        "UI_EquipIcon_Catalyst_DandelionPoem" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_DandelionPoem.png"
        )),
        "UI_EquipIcon_Catalyst_Dvalin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Dvalin.png"
        )),
        "UI_EquipIcon_Catalyst_Everfrost" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Everfrost.png"
        )),
        "UI_EquipIcon_Catalyst_Exotic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Exotic.png"
        )),
        "UI_EquipIcon_Catalyst_FairyGarden" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_FairyGarden.png"
        )),
        "UI_EquipIcon_Catalyst_Figurines" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Figurines.png"
        )),
        "UI_EquipIcon_Catalyst_Fossil" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Fossil.png"
        )),
        "UI_EquipIcon_Catalyst_Fourwinds" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Fourwinds.png"
        )),
        "UI_EquipIcon_Catalyst_FrostScepter" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_FrostScepter.png"
        )),
        "UI_EquipIcon_Catalyst_GlintstoneCatalyst" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_GlintstoneCatalyst.png"
        )),
        "UI_EquipIcon_Catalyst_Ilmarinen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Ilmarinen.png"
        )),
        "UI_EquipIcon_Catalyst_Isikhulu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Isikhulu.png"
        )),
        "UI_EquipIcon_Catalyst_Iudex" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Iudex.png"
        )),
        "UI_EquipIcon_Catalyst_Jyanome" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Jyanome.png"
        )),
        "UI_EquipIcon_Catalyst_Kaleido" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Kaleido.png"
        )),
        "UI_EquipIcon_Catalyst_Kunwu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Kunwu.png"
        )),
        "UI_EquipIcon_Catalyst_Ludiharpastum" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Ludiharpastum.png"
        )),
        "UI_EquipIcon_Catalyst_MechaPufferfish" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_MechaPufferfish.png"
        )),
        "UI_EquipIcon_Catalyst_MenulisRing" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_MenulisRing.png"
        )),
        "UI_EquipIcon_Catalyst_Morax" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Morax.png"
        )),
        "UI_EquipIcon_Catalyst_MountainGale" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_MountainGale.png"
        )),
        "UI_EquipIcon_Catalyst_Narukami" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Narukami.png"
        )),
        "UI_EquipIcon_Catalyst_Outlaw" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Outlaw.png"
        )),
        "UI_EquipIcon_Catalyst_Pleroma" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Pleroma.png"
        )),
        "UI_EquipIcon_Catalyst_Proto" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Proto.png"
        )),
        "UI_EquipIcon_Catalyst_Resurrection" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Resurrection.png"
        )),
        "UI_EquipIcon_Catalyst_SakuraFan" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_SakuraFan.png"
        )),
        "UI_EquipIcon_Catalyst_SandMemoria" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_SandMemoria.png"
        )),
        "UI_EquipIcon_Catalyst_SeeliesLute" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_SeeliesLute.png"
        )),
        "UI_EquipIcon_Catalyst_Sistrum" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Sistrum.png"
        )),
        "UI_EquipIcon_Catalyst_Theocrat" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Theocrat.png"
        )),
        "UI_EquipIcon_Catalyst_Troupe" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Troupe.png"
        )),
        "UI_EquipIcon_Catalyst_Truelens" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Truelens.png"
        )),
        "UI_EquipIcon_Catalyst_Umpakati" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Umpakati.png"
        )),
        "UI_EquipIcon_Catalyst_VaresaTransformer" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_VaresaTransformer.png"
        )),
        "UI_EquipIcon_Catalyst_Vorpal" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Vorpal.png"
        )),
        "UI_EquipIcon_Catalyst_Wheatley" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Wheatley.png"
        )),
        "UI_EquipIcon_Catalyst_Yue" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Yue.png"
        )),
        "UI_EquipIcon_Catalyst_Zephyrus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Zephyrus.png"
        )),
        "UI_EquipIcon_Catalyst_Ziedas" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Catalyst_Ziedas.png"
        )),
        "UI_EquipIcon_Claymore_Anchor" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Anchor.png"
        )),
        "UI_EquipIcon_Claymore_Arakalari" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Arakalari.png"
        )),
        "UI_EquipIcon_Claymore_Bakufu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Bakufu.png"
        )),
        "UI_EquipIcon_Claymore_BeastTamer" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_BeastTamer.png"
        )),
        "UI_EquipIcon_Claymore_Blackrock" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Blackrock.png"
        )),
        "UI_EquipIcon_Claymore_Champion" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Champion.png"
        )),
        "UI_EquipIcon_Claymore_CrystallineSword" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_CrystallineSword.png"
        )),
        "UI_EquipIcon_Claymore_Deshret" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Deshret.png"
        )),
        "UI_EquipIcon_Claymore_Dragonfell" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Dragonfell.png"
        )),
        "UI_EquipIcon_Claymore_Dvalin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Dvalin.png"
        )),
        "UI_EquipIcon_Claymore_EmeraldSword" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_EmeraldSword.png"
        )),
        "UI_EquipIcon_Claymore_EnsisAquilonis" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_EnsisAquilonis.png"
        )),
        "UI_EquipIcon_Claymore_EscapeWheel" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_EscapeWheel.png"
        )),
        "UI_EquipIcon_Claymore_Exotic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Exotic.png"
        )),
        "UI_EquipIcon_Claymore_Fleurfair" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Fleurfair.png"
        )),
        "UI_EquipIcon_Claymore_Fossil" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Fossil.png"
        )),
        "UI_EquipIcon_Claymore_GlintstoneClaymore" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_GlintstoneClaymore.png"
        )),
        "UI_EquipIcon_Claymore_GoldenVerdict" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_GoldenVerdict.png"
        )),
        "UI_EquipIcon_Claymore_Ilmarinen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Ilmarinen.png"
        )),
        "UI_EquipIcon_Claymore_Isikhulu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Isikhulu.png"
        )),
        "UI_EquipIcon_Claymore_Itadorimaru" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Itadorimaru.png"
        )),
        "UI_EquipIcon_Claymore_Kione" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Kione.png"
        )),
        "UI_EquipIcon_Claymore_Kunwu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Kunwu.png"
        )),
        "UI_EquipIcon_Claymore_Lapis" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Lapis.png"
        )),
        "UI_EquipIcon_Claymore_Maria" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Maria.png"
        )),
        "UI_EquipIcon_Claymore_Mechanic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Mechanic.png"
        )),
        "UI_EquipIcon_Claymore_MillenniaTuna" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_MillenniaTuna.png"
        )),
        "UI_EquipIcon_Claymore_NatlanEventVennessa" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_NatlanEventVennessa.png"
        )),
        "UI_EquipIcon_Claymore_Perdue" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Perdue.png"
        )),
        "UI_EquipIcon_Claymore_Pleroma" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Pleroma.png"
        )),
        "UI_EquipIcon_Claymore_Polilith" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Polilith.png"
        )),
        "UI_EquipIcon_Claymore_Proto" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Proto.png"
        )),
        "UI_EquipIcon_Claymore_RadianceSword" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_RadianceSword.png"
        )),
        "UI_EquipIcon_Claymore_Theocrat" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Theocrat.png"
        )),
        "UI_EquipIcon_Claymore_Troupe" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Troupe.png"
        )),
        "UI_EquipIcon_Claymore_Umpakati" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Umpakati.png"
        )),
        "UI_EquipIcon_Claymore_Vorpal" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Vorpal.png"
        )),
        "UI_EquipIcon_Claymore_Widsith" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Widsith.png"
        )),
        "UI_EquipIcon_Claymore_Wolfmound" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Wolfmound.png"
        )),
        "UI_EquipIcon_Claymore_Zephyrus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Claymore_Zephyrus.png"
        )),
        "UI_EquipIcon_Pole_Aoandon" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Aoandon.png"
        )),
        "UI_EquipIcon_Pole_Arakalari" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Arakalari.png"
        )),
        "UI_EquipIcon_Pole_Bakufu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Bakufu.png"
        )),
        "UI_EquipIcon_Pole_Blackrock" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Blackrock.png"
        )),
        "UI_EquipIcon_Pole_BloodMoon" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_BloodMoon.png"
        )),
        "UI_EquipIcon_Pole_Caduceus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Caduceus.png"
        )),
        "UI_EquipIcon_Pole_Carbine" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Carbine.png"
        )),
        "UI_EquipIcon_Pole_Deshret" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Deshret.png"
        )),
        "UI_EquipIcon_Pole_Dvalin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Dvalin.png"
        )),
        "UI_EquipIcon_Pole_Everfrost" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Everfrost.png"
        )),
        "UI_EquipIcon_Pole_Exotic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Exotic.png"
        )),
        "UI_EquipIcon_Pole_FaesCrystalle" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_FaesCrystalle.png"
        )),
        "UI_EquipIcon_Pole_Gladiator" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Gladiator.png"
        )),
        "UI_EquipIcon_Pole_GlintstonePolearm" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_GlintstonePolearm.png"
        )),
        "UI_EquipIcon_Pole_Homa" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Homa.png"
        )),
        "UI_EquipIcon_Pole_Ilmarinen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Ilmarinen.png"
        )),
        "UI_EquipIcon_Pole_Isikhulu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Isikhulu.png"
        )),
        "UI_EquipIcon_Pole_Krivule" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Krivule.png"
        )),
        "UI_EquipIcon_Pole_Kunwu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Kunwu.png"
        )),
        "UI_EquipIcon_Pole_Lapis" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Lapis.png"
        )),
        "UI_EquipIcon_Pole_Maria" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Maria.png"
        )),
        "UI_EquipIcon_Pole_Mechanic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Mechanic.png"
        )),
        "UI_EquipIcon_Pole_Morax" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Morax.png"
        )),
        "UI_EquipIcon_Pole_Mori" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Mori.png"
        )),
        "UI_EquipIcon_Pole_Muguet" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Muguet.png"
        )),
        "UI_EquipIcon_Pole_Narukami" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Narukami.png"
        )),
        "UI_EquipIcon_Pole_Perdix" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Perdix.png"
        )),
        "UI_EquipIcon_Pole_Proto" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Proto.png"
        )),
        "UI_EquipIcon_Pole_Santika" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Santika.png"
        )),
        "UI_EquipIcon_Pole_Shanty" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Shanty.png"
        )),
        "UI_EquipIcon_Pole_Stardust" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Stardust.png"
        )),
        "UI_EquipIcon_Pole_Theocrat" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Theocrat.png"
        )),
        "UI_EquipIcon_Pole_Trident" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Trident.png"
        )),
        "UI_EquipIcon_Pole_TummaLyhty" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_TummaLyhty.png"
        )),
        "UI_EquipIcon_Pole_Umpakati" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Umpakati.png"
        )),
        "UI_EquipIcon_Pole_Vorpal" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Vorpal.png"
        )),
        "UI_EquipIcon_Pole_Windvane" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Windvane.png"
        )),
        "UI_EquipIcon_Pole_Zephyrus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Pole_Zephyrus.png"
        )),
        "UI_EquipIcon_Sword_Amenoma" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Amenoma.png"
        )),
        "UI_EquipIcon_Sword_Arakalari" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Arakalari.png"
        )),
        "UI_EquipIcon_Sword_Ayus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Ayus.png"
        )),
        "UI_EquipIcon_Sword_Bakufu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Bakufu.png"
        )),
        "UI_EquipIcon_Sword_Blackrock" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Blackrock.png"
        )),
        "UI_EquipIcon_Sword_Bloodstained" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Bloodstained.png"
        )),
        "UI_EquipIcon_Sword_Boreas" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Boreas.png"
        )),
        "UI_EquipIcon_Sword_Deshret" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Deshret.png"
        )),
        "UI_EquipIcon_Sword_Dvalin" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Dvalin.png"
        )),
        "UI_EquipIcon_Sword_Estoc" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Estoc.png"
        )),
        "UI_EquipIcon_Sword_Exotic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Exotic.png"
        )),
        "UI_EquipIcon_Sword_Fajian" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Fajian.png"
        )),
        "UI_EquipIcon_Sword_Falcon" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Falcon.png"
        )),
        "UI_EquipIcon_Sword_Fossil" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Fossil.png"
        )),
        "UI_EquipIcon_Sword_GlintstoneSword" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_GlintstoneSword.png"
        )),
        "UI_EquipIcon_Sword_Ilmarinen" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Ilmarinen.png"
        )),
        "UI_EquipIcon_Sword_Isikhulu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Isikhulu.png"
        )),
        "UI_EquipIcon_Sword_Kasabouzu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Kasabouzu.png"
        )),
        "UI_EquipIcon_Sword_Kunwu" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Kunwu.png"
        )),
        "UI_EquipIcon_Sword_Machination" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Machination.png"
        )),
        "UI_EquipIcon_Sword_Magnum" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Magnum.png"
        )),
        "UI_EquipIcon_Sword_Mechanic" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Mechanic.png"
        )),
        "UI_EquipIcon_Sword_Miekka" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Miekka.png"
        )),
        "UI_EquipIcon_Sword_Morax" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Morax.png"
        )),
        "UI_EquipIcon_Sword_Motsognir" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Motsognir.png"
        )),
        "UI_EquipIcon_Sword_Narukami" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Narukami.png"
        )),
        "UI_EquipIcon_Sword_Needle" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Needle.png"
        )),
        "UI_EquipIcon_Sword_Opus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Opus.png"
        )),
        "UI_EquipIcon_Sword_OuterSword" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_OuterSword.png"
        )),
        "UI_EquipIcon_Sword_Outlaw" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Outlaw.png"
        )),
        "UI_EquipIcon_Sword_Pleroma" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Pleroma.png"
        )),
        "UI_EquipIcon_Sword_Proto" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Proto.png"
        )),
        "UI_EquipIcon_Sword_Psalmus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Psalmus.png"
        )),
        "UI_EquipIcon_Sword_Purewill" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Purewill.png"
        )),
        "UI_EquipIcon_Sword_Regalis" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Regalis.png"
        )),
        "UI_EquipIcon_Sword_Rockkiller" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Rockkiller.png"
        )),
        "UI_EquipIcon_Sword_SacrificialNgombe" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_SacrificialNgombe.png"
        )),
        "UI_EquipIcon_Sword_Samosvist" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Samosvist.png"
        )),
        "UI_EquipIcon_Sword_SerpentTooth" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_SerpentTooth.png"
        )),
        "UI_EquipIcon_Sword_SilverwareSaw" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_SilverwareSaw.png"
        )),
        "UI_EquipIcon_Sword_SpikedStake" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_SpikedStake.png"
        )),
        "UI_EquipIcon_Sword_Swanlake" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Swanlake.png"
        )),
        "UI_EquipIcon_Sword_Theocrat" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Theocrat.png"
        )),
        "UI_EquipIcon_Sword_Troupe" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Troupe.png"
        )),
        "UI_EquipIcon_Sword_Umpakati" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Umpakati.png"
        )),
        "UI_EquipIcon_Sword_Vorpal" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Vorpal.png"
        )),
        "UI_EquipIcon_Sword_WeaponQuestSnezhnaya" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_WeaponQuestSnezhnaya.png"
        )),
        "UI_EquipIcon_Sword_Widsith" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Widsith.png"
        )),
        "UI_EquipIcon_Sword_XochitlsTube" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_XochitlsTube.png"
        )),
        "UI_EquipIcon_Sword_Youtou" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Youtou.png"
        )),
        "UI_EquipIcon_Sword_Zephyrus" => Some(include_bytes!(
            "../../../assets/gacha_icons/UI_EquipIcon_Sword_Zephyrus.png"
        )),
        _ => None,
    }
}
