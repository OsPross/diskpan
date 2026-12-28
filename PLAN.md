# Diskpan

Aplikacja open source, która pokazuje, co zajmuje miejsce na dysku, mówi prostym językiem, co to jest, i pomaga to bezpiecznie usunąć. Najpierw Windows, potem Linux.

## Czym się różni

Podobne aplikacje już istnieją, np. [Roomy](https://github.com/krezio/roomy) (Windows, open source). [Blackbox](#porównanie-z-blackboxem) ma już mapę, duplikaty i czyszczenie cache. Diskpan stawia na:

- sprzątanie projektów programistycznych,
- historię: co urosło od ostatniego skanu,
- duplikaty,
- Windows i Linux.

## Jak to działa

1. Wybierasz dysk albo folder i klikasz **Skanuj**.
2. Podczas skanu na żywo rosną liczniki plików i rozmiaru. Skan można przerwać.
3. Dostajesz przegląd: ile jest zajęte, ile da się odzyskać i gdzie.
4. Wchodzisz w mapę lub kategorię i zaznaczasz, co usunąć.
5. Przed usunięciem widzisz pełną listę ścieżek i łączny rozmiar.
6. Pliki trafiają do kosza, a operacja do historii.

Pliki w koszu nadal zajmują miejsce. Aplikacja mówi to wprost: „przeniesiono 4 GB, zwolni się po opróżnieniu kosza”.

## Ekrany

| Ekran | Co pokazuje |
|---|---|
| Przegląd | Pierścień zajętości, miejsce do odzyskania, największe foldery |
| Mapa | Kafelki proporcjonalne do rozmiaru, kolory według rodzaju plików, wchodzenie w głąb, największe pliki |
| Śmieci | Temp, cache, miniatury, logi, kosz |
| Gry | Cache shaderów, resztki po grach, dawno nieuruchamiane gry |
| Programowanie | `node_modules`, `target`, `venv`, Docker |
| Duplikaty | Grupy identycznych plików, zawsze zostaje co najmniej jeden |
| Resztki | Foldery po odinstalowanych programach |
| Historia | Co i kiedy usunięto, jak zmieniał się dysk |
| Ustawienia | Motyw, język, wykluczone foldery, aktualizacje |

Każda pozycja ma ocenę:

- **Bezpieczne**: odtworzy się samo
- **Sprawdź**: może być potrzebne, decyzja należy do użytkownika
- **Nie ruszaj**: widoczne na mapie, ale bez możliwości usunięcia

## Wygląd

- Minimalistycznie: dużo pustej przestrzeni, jeden kolor akcentu, cienkie linie, bez gradientów i ramek w ramkach.
- Motyw jasny i ciemny, domyślnie zgodny z systemem. Ciemny jest w pełni czarny (OLED), razem z paskiem tytułu.
- Wąski pasek z ikonami po lewej, treść po prawej, jeden główny przycisk na ekran.
- Kolory oznaczają ocenę bezpieczeństwa albo, na mapie, rodzaj plików. Zawsze towarzyszy im ikona, tekst lub legenda.

```
+----+--------------------------------------------+
| o  |  Dysk C:                       [ Skanuj ]  |
| #  |                                            |
| ~  |      ( 71% )     Do odzyskania: 38 GB      |
| =  |                                            |
|    |  Śmieci          12 GB   bezpieczne    >   |
|    |  Programowanie   19 GB   bezpieczne    >   |
| *  |  Duplikaty        7 GB   sprawdź       >   |
+----+--------------------------------------------+
```
(liczby są przykładowe)

### Animacje

- Liczniki i pierścień płynnie rosną podczas skanu.
- Kliknięty kafelek mapy rozszerza się do całego widoku, a powrót działa odwrotnie.
- Usunięte pozycje zwijają się, a pierścień się opróżnia.
- Przejścia trwają 150-300 ms i nie blokują klikania.
- Przy systemowym ustawieniu „ogranicz ruch” animacje są wyłączone.

## Technologia

- **Tauri 2 + Rust**: skanowanie, reguły, usuwanie, aktualizacje
- **Svelte + TypeScript + Vite**: interfejs i animacje
- **Canvas**: mapa kafelków, żeby działała płynnie przy tysiącach elementów
- **Pliki JSON**: historia i rozmiary folderów z poprzednich skanów, tylko na tym komputerze
- **Reguły w plikach TOML**: nową kategorię śmieci można dodać bez zmiany logiki, co ułatwia innym współtworzenie

```
src/                 interfejs
src-tauri/src/
  scan/              skaner
  projects/          sprzątanie projektów
  junk/              temp, cache, logi
  clean/             kosz i dziennik usuniętych
  history/           zapisane skany i porównania
src-tauri/rules/     pliki TOML
.github/workflows/   testy i wydania
```

## Bezpieczeństwo plików

- Interfejs nie usuwa ścieżek bezpośrednio. Przekazuje pozycje ze skanu, a Rust ponownie sprawdza każdą przed usunięciem.
- Lista chronionych miejsc (m.in. `Windows`, `Program Files`, katalog główny dysku) jest wpisana w kod i reguły nie mogą jej obejść.
- Skaner i usuwanie nie wchodzą w dowiązania symboliczne ani junctions.
- Aplikacja działa bez uprawnień administratora. Niedostępne foldery są pokazane jako pominięte.
- Testy usuwania działają wyłącznie na sztucznych folderach tymczasowych.
- Żadnej telemetrii. Aplikacja łączy się z siecią tylko po aktualizacje.

## Open source i aktualizacje

1. Kod leży w publicznym repozytorium na GitHubie. Proponowana licencja: MIT.
2. Każda zmiana uruchamia testy w GitHub Actions.
3. Tag, np. `v0.2.0`, uruchamia testy, buduje instalator i tworzy szkic wydania w GitHub Releases. Użytkownicy widzą go dopiero po ręcznej publikacji.
4. Aplikacja sprawdza wydania przy starcie, pokazuje listę zmian i pyta, czy zainstalować.
5. Paczki aktualizacji są podpisane, a aplikacja odrzuca te z błędnym podpisem. Klucz prywatny jest w sekretach GitHuba i w kopii zapasowej, nigdy w repozytorium. Jego utrata odcina zainstalowane wersje od aktualizacji.

Bez płatnego certyfikatu Windows SmartScreen może ostrzegać przy pierwszej instalacji.

## Etapy

- [x] **0. Szkielet**: Tauri, Svelte, motywy, nawigacja, testy w CI
- [x] **1. Skaner i mapa**: skan z postępem i przerywaniem, przegląd, mapa z animacją
- [x] **2. Projekty**: reguły, oceny, podgląd, kosz; `node_modules`, `target`, `venv`. Bez Dockera, bo jego danych nie da się przenieść do kosza
- [x] **3. Historia**: porównywanie skanów, co urosło, co usunięto
- [x] **4. Śmieci**: temp, cache, logi. Tylko Windows, reguły dla Linuksa w etapie 6
- [ ] **5. Wydanie 0.1**: instalator, podpisane aktualizacje, README ze zrzutami
- [ ] **6. Linux**: osobne reguły, AppImage i deb
- [x] **7. Duplikaty**: rozmiar, potem fragment, potem pełny hash. Bez programów, gier i projektów
- [ ] **8. Gry i strażnik miejsca**: cache shaderów, ostrzeżenia, ikona w zasobniku
- [ ] **9. Resztki po programach**: na końcu, bo najłatwiej tu o pomyłkę

Etap 1 jest gotowy, gdy sumy zgadzają się z kontrolnym folderem testowym, a okno reaguje podczas skanu całego dysku.

## Wymagania do budowania

- Node.js, Rust (stable)
- Windows: Visual Studio C++ Build Tools
- Linux: pakiety WebKitGTK, lista w `.github/workflows/ci.yml`

## Porównanie z Blackboxem

Wersja 1.2.0, na podstawie okna programu, zapisanych przez niego danych i tekstów w pliku programu.

| Funkcja | Blackbox | Diskpan |
|---|---|---|
| Mapa dysku | jest | jest |
| Foldery, które rosną | jest, od 100 MB, skany co najmniej pół doby od siebie | jest, od 50 MB, z dowolnym zapisanym skanem |
| Cache programów i gier | jest | programy: jest, gry: w planie |
| Duplikaty | są, od 1 MB, pomija repozytoria | są, od 1 MB, pomija programy, gry i projekty |
| Resztki po programach | są | w planie |
| Projekty: node_modules, target, venv | nie znaleziono | jest |
| Czujniki, crashe, gry, optymalizacja | są | poza zakresem |
