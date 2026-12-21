// 管理者のプロフィール画像(P2-Admin-Profile の 72px の丸)。画像が無ければ人の形のアイコン
import { resolveAdminMediaUrl } from "../api/client";
import { PersonIcon } from "./icons";

type AdminAvatarProps = {
  imageUrl: string | null;
  name: string;
};

export function AdminAvatar({ imageUrl, name }: AdminAvatarProps) {
  return imageUrl ? (
    <img src={resolveAdminMediaUrl(imageUrl)} alt={name} className="pav" />
  ) : (
    <div className="pav" role="img" aria-label="初期画像">
      <PersonIcon />
    </div>
  );
}
