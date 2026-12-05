// settings/src/minitoml.h — najmanji mogući TOML čitač za themes.toml i appearance.toml.
// Podržava: komentare (#), [tabele] i [a.b], nizove tabela [[a]], ključ = "string" | broj | true/false | ["niz", "stringova"].
// To je sve što ova dva fajla sadrže; za složeniji TOML treba prava biblioteka.
#pragma once

#include <QMap>
#include <QString>
#include <QVariant>

namespace minitoml {

// tabela ("" za korijen, "themes.dracula", "mouse", ...) → ključ → vrijednost
using Document = QMap<QString, QMap<QString, QVariant>>;

// `[[ime]]` se čuva kao tabela "ime#0", "ime#1"…; `arrayTables` ih vraća redom.
Document parse(const QString& text);
QList<QMap<QString, QVariant>> arrayTables(const Document& doc, const QString& name);
QString quote(const QString& s);
QString quoteList(const QStringList& l);   // ["a", "b"]   // "…" sa escape-ovanjem \ i "

// Ko je vlasnik kojih ključeva pri snimanju (merge).
struct Ownership {
    QStringList managed;                  // odeljci koje piše program ("" = korijen); ostali ostaju doslovno
    QStringList fullyOwned;               // odeljci čiji ključ nestaje kad ga program više ne piše (npr. prečice)
    QMap<QString, QStringList> optional;  // ključevi koje program nekad izostavi = briše (npr. windows.border_width)
    QStringList arrays;                   // nizovi tabela [[ime]] koje program uvijek piše iznova
};

// Upiši vrijednosti iz `generated` u `original` tako da ostanu komentari, redoslijed, formatiranje
// nepromijenjenih vrijednosti i ključevi koje program ne poznaje. Nepromijenjena vrijednost zadržava
// svoj red doslovno (i komentar na kraju reda); promijenjena dobija red iz `generated`; novi ključevi
// idu na kraj svog odeljka, novi odeljci na kraj fajla. Prazan `original` → `generated`.
QString merge(const QString& original, const QString& generated, const Ownership& own);

}  // namespace minitoml
