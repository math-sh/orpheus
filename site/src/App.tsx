import { BoardDemo } from "./components/BoardDemo";
import { Faq } from "./components/Faq";
import { Features } from "./components/Features";
import { Footer } from "./components/Footer";
import { Header } from "./components/Header";
import { Hero } from "./components/Hero";
import { Install } from "./components/Install";
import { Review } from "./components/Review";
import { Steps } from "./components/Steps";
import { Teams } from "./components/Teams";
import { useLang } from "./i18n";

export function App() {
  const { lang, setLang, t } = useLang();
  return (
    <>
      <Header t={t} lang={lang} setLang={setLang} />
      <main>
        <Hero t={t} />
        <BoardDemo t={t} />
        <Steps t={t} />
        <Review t={t} />
        <Teams t={t} />
        <Features t={t} />
        <Install t={t} lang={lang} />
        <Faq t={t} />
      </main>
      <Footer t={t} />
    </>
  );
}
