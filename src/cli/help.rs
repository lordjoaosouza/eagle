use crate::t;

const PT: &str = "Eagle: controle seus computadores pela sua tailnet

  eagle                        fica no tray e compartilha este computador
  eagle janela                 abre a janela principal
  eagle conectar <computador>  abre a tela de outro computador
  eagle lista                  mostra os computadores e quem está conectado
  eagle arquivos <computador>  abre os arquivos dele no gerenciador de arquivos
  eagle enviar <computador> <arquivos>   envia para a pasta Downloads de lá
  eagle atualizar              instala a versão mais nova e abre de novo
  eagle servir                 compartilha sem tray (servidores)";

const EN: &str = "Eagle: control your computers over your tailnet

  eagle                        stays in the tray and shares this computer
  eagle window                 opens the main window
  eagle connect <computer>     opens another computer's screen
  eagle list                   shows the computers and who is connected
  eagle files <computer>       opens its files in the file manager
  eagle send <computer> <files>   sends to the Downloads folder over there
  eagle update                 installs the newest version and reopens
  eagle serve                  shares without a tray (servers)";

pub fn text() -> &'static str {
    t!(PT, EN)
}
