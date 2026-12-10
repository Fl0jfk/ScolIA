//! Socle 35, web W2 : parité entre les DTO serveur (`Serialize`) et les DTO du web (`ent-types::inclusion`).
//! Sans base : on sérialise le type serveur et on le relit comme le web le fera.

use crate::inclusion_in3b::{EleveAmenage, MesureServie};
use crate::inclusion_in4a::{MonAccompagne, NoteVue, PlageVue, NOTE_MAX};
use chrono::{NaiveTime, TimeZone, Utc};
use ent_types::inclusion as web;
use uuid::Uuid;

#[test]
fn w2_eleve_amenage_se_relit_cote_web() {
    let s = EleveAmenage {
        eleve_id: Uuid::from_u128(1),
        nom: "Potter".into(),
        prenom: "Harry".into(),
        classe: Some("5B".into()),
        mesures: vec![MesureServie { code: "tiers_temps".into(), libelle: "Tiers-temps".into() }],
        lu: false,
    };
    let w: web::EleveAmenageDto = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(w.eleve_id, s.eleve_id);
    assert_eq!((w.nom.as_str(), w.prenom.as_str()), ("Potter", "Harry"));
    assert_eq!(w.classe.as_deref(), Some("5B"));
    assert_eq!(w.mesures, vec![web::MesureServieDto { code: "tiers_temps".into(), libelle: "Tiers-temps".into() }]);
    assert!(!w.lu);
    // Sans classe : `null` se lit.
    let sans = EleveAmenage { classe: None, ..s };
    let w: web::EleveAmenageDto = serde_json::from_value(serde_json::to_value(&sans).unwrap()).unwrap();
    assert_eq!(w.classe, None);
}

#[test]
fn w2_accompagne_et_note_se_relisent_cote_web() {
    let debut = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
    let fin = NaiveTime::from_hms_opt(10, 5, 0).unwrap();
    let s = MonAccompagne {
        accompagnement_id: Uuid::from_u128(2),
        eleve_id: Uuid::from_u128(3),
        nom: "Granger".into(),
        prenom: "Hermione".into(),
        type_accompagnement: "individuelle".into(),
        plages: vec![PlageVue { nature: "cours".into(), jour_semaine: 1, debut, fin }],
        mesures: vec![MesureServie { code: "c".into(), libelle: "L".into() }],
    };
    let w: web::MonAccompagneDto = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(w.plages, vec![web::PlageDto { nature: "cours".into(), jour_semaine: 1, debut, fin }]);
    assert_eq!(w.type_accompagnement, "individuelle");
    assert_eq!(w.mesures.len(), 1);

    let n = NoteVue { id: Uuid::from_u128(4), cree_le: Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap(), texte: "Il aime les consignes écrites.".into() };
    let w: web::NoteAccompagnementDto = serde_json::from_value(serde_json::to_value(&n).unwrap()).unwrap();
    assert_eq!((w.id, w.cree_le, w.texte.as_str()), (n.id, n.cree_le, n.texte.as_str()));
}

/// Les corps envoyés par le web sont lus par le serveur (mêmes noms de champs) et la borne des notes est la même.
#[test]
fn w2_corps_du_web_lus_par_le_serveur_et_borne_des_notes() {
    let id = Uuid::from_u128(5);
    let corps = serde_json::to_value(web::AccuserLectureDto { eleve_id: id }).unwrap();
    let lu: crate::inclusion_in3b::AccuserLecture = serde_json::from_value(corps).unwrap();
    assert_eq!(lu.eleve_id, id);
    let corps = serde_json::to_value(web::NouvelleNoteDto { texte: "ok".into() }).unwrap();
    let lu: crate::inclusion_in4a::NouvelleNote = serde_json::from_value(corps).unwrap();
    assert_eq!(lu.texte, "ok");
    assert_eq!(NOTE_MAX, web::NOTE_ACCOMPAGNEMENT_MAX);
}
