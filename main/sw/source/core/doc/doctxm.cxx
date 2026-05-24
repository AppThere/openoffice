/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"


#include <limits.h>
#include <hintids.hxx>

#define _SVSTDARR_STRINGSSORT
#include <svl/svstdarr.hxx>
#include <editeng/langitem.hxx>
#include <editeng/brkitem.hxx>
#include <editeng/tstpitem.hxx>
#include <editeng/lrspitem.hxx>
#include <sot/clsids.hxx>
#include <docsh.hxx>
#include <ndole.hxx>
#include <txttxmrk.hxx>
#include <fmtinfmt.hxx>
#include <fmtpdsc.hxx>
#include <frmfmt.hxx>
#include <fmtfsize.hxx>
#include <frmatr.hxx>
#include <pagedesc.hxx>
#include <doc.hxx>
#include <IDocumentUndoRedo.hxx>
#include <pagefrm.hxx>
#include <ndtxt.hxx>
#include <swtable.hxx>
#include <doctxm.hxx>
#include <txmsrt.hxx>
#include <rolbck.hxx>
#include <poolfmt.hxx>
#include <txtfrm.hxx>
#include <rootfrm.hxx>
#include <UndoAttribute.hxx>
#include <swundo.hxx>
#include <mdiexp.hxx>
#include <docary.hxx>
#include <charfmt.hxx>
#include <fchrfmt.hxx>
#include <fldbas.hxx>
#include <fmtfld.hxx>
#include <txtfld.hxx>
#include <expfld.hxx>
#include <chpfld.hxx>
#include <mvsave.hxx>
#include <node2lay.hxx>
#include <SwStyleNameMapper.hxx>
#include <breakit.hxx>
#include <editsh.hxx>
#include <scriptinfo.hxx>
#include <switerator.hxx>

using namespace ::com::sun::star;

const sal_Unicode cNumRepl		= '@';
const sal_Unicode cEndPageNum 	= '~';
const sal_Char __FAR_DATA sPageDeli[] = ", ";

SV_IMPL_PTRARR(SwTOXSortTabBases, SwTOXSortTabBasePtr)

TYPEINIT2( SwTOXBaseSection, SwTOXBase, SwSection );	// fuers RTTI

/*--------------------------------------------------------------------
	 Beschreibung: Marke loeschen
 --------------------------------------------------------------------*/


/*--------------------------------------------------------------------
	 Beschreibung: Traveln zwischen TOXMarks
 --------------------------------------------------------------------*/




const SwTOXBaseSection* SwDoc::InsertTableOf( const SwPosition& rPos,
												const SwTOXBase& rTOX,
												const SfxItemSet* pSet,
												sal_Bool bExpand )
{
    GetIDocumentUndoRedo().StartUndo( UNDO_INSTOX, NULL );

	sSectNm = GetUniqueTOXBaseName( *rTOX.GetTOXType(), &sSectNm );
	SwPaM aPam( rPos );
    SwSectionData aSectionData( TOX_CONTENT_SECTION, sSectNm );
    if (pNewSection)
    {
        SwSectionNode *const pSectNd = pNewSection->GetFmt()->GetSectionNode();
        pNewSection->SetTOXName(sSectNm); // rTOX may have had no name...

		if( bExpand )
        {
            // OD 19.03.2003 #106329# - add value for 2nd parameter = true to
            // indicate, that a creation of a new table of content has to be performed.
            // Value of 1st parameter = default value.
            pNewSection->Update( 0, true );
        }
		else if( 1 == rTOX.GetTitle().Len() && IsInReading() )
		// insert title of TOX
		{
			// then insert the headline section
			SwNodeIndex aIdx( *pSectNd, +1 );

			SwTxtNode* pHeadNd = GetNodes().MakeTxtNode( aIdx,
							GetTxtCollFromPool( RES_POOLCOLL_STANDARD ) );
	const SwNode& rNd = rPos.nNode.GetNode();
	const SwSectionNode* pSectNd = rNd.FindSectionNode();
	while( pSectNd )
	{
		SectionType eT = pSectNd->GetSection().GetType();
		if( TOX_CONTENT_SECTION == eT )
		{
			ASSERT( pSectNd->GetSection().ISA( SwTOXBaseSection ),
					"keine TOXBaseSection!" );
			SwTOXBaseSection& rTOXSect = (SwTOXBaseSection&)
												pSectNd->GetSection();
			return &rTOXSect;
		}
        pSectNd = pSectNd->StartOfSectionNode()->FindSectionNode();
	}
	return 0;
}



void	SwDoc::SetDefaultTOXBase(const SwTOXBase& rBase)
{
    SwTOXBase** prBase = 0;
	switch(rBase.GetType())
	{
	case  TOX_CONTENT: 			prBase = &pDefTOXBases->pContBase; break;
	case  TOX_INDEX:            prBase = &pDefTOXBases->pIdxBase;  break;
	case  TOX_USER:             prBase = &pDefTOXBases->pUserBase; break;
	case  TOX_TABLES:           prBase = &pDefTOXBases->pTblBase;  break;
	case  TOX_OBJECTS:          prBase = &pDefTOXBases->pObjBase;  break;
	case  TOX_ILLUSTRATIONS:    prBase = &pDefTOXBases->pIllBase;  break;
	case  TOX_AUTHORITIES:		prBase = &pDefTOXBases->pAuthBase; break;
	}
	if(*prBase)
		delete (*prBase);
	(*prBase) = new SwTOXBase(rBase);
}

/*--------------------------------------------------------------------
	 Beschreibung: Verzeichnis loeschen
 --------------------------------------------------------------------*/


sal_Bool SwDoc::DeleteTOX( const SwTOXBase& rTOXBase, sal_Bool bDelNodes )
{
    // its only delete the TOX, not the nodes
    sal_Bool bRet = sal_False;
    ASSERT( rTOXBase.ISA( SwTOXBaseSection ), "keine TOXBaseSection!" );

    const SwTOXBaseSection& rTOXSect = (const SwTOXBaseSection&)rTOXBase;
    SwSectionFmt* pFmt = rTOXSect.GetFmt();
    if( pFmt )
    {
        GetIDocumentUndoRedo().StartUndo( UNDO_CLEARTOXRANGE, NULL );

		DelSectionFmt( pFmt, bDelNodes );

        GetIDocumentUndoRedo().EndUndo( UNDO_CLEARTOXRANGE, NULL );
		bRet = sal_True;
    }

    return bRet;
}

/*--------------------------------------------------------------------
	 Beschreibung:	Verzeichnistypen verwalten
 --------------------------------------------------------------------*/

sal_uInt16 SwDoc::GetTOXTypeCount(TOXTypes eTyp) const
{
	const SwTOXTypePtr * ppTTypes = pTOXTypes->GetData();
	sal_uInt16 nCnt = 0;
	for( sal_uInt16 n = 0; n < pTOXTypes->Count(); ++n, ++ppTTypes )
		if( eTyp == (*ppTTypes)->GetType() )
			++nCnt;
	return nCnt;
	const SwTOXTypePtr * ppTTypes = pTOXTypes->GetData();
	sal_uInt16 nCnt = 0;
	for( sal_uInt16 n = 0; n < pTOXTypes->Count(); ++n, ++ppTTypes )
		if( eTyp == (*ppTTypes)->GetType() && nCnt++ == nId )
			return (*ppTTypes);
	return 0;
}



String SwDoc::GetUniqueTOXBaseName( const SwTOXType& rType,
									const String* pChkStr ) const
{
	sal_uInt16 n;
	const SwSectionNode* pSectNd;
	const SwSection* pSect;

	if(pChkStr && !pChkStr->Len())
		pChkStr = 0;
	String aName( rType.GetTypeName() );
	xub_StrLen nNmLen = aName.Len();

    sal_uInt16 nNum = 0;
    sal_uInt16 nTmp = 0;
    sal_uInt16 nFlagSize = ( pSectionFmtTbl->Count() / 8 ) +2;
	sal_uInt8* pSetFlags = new sal_uInt8[ nFlagSize ];
	memset( pSetFlags, 0, nFlagSize );

	for( n = 0; n < pSectionFmtTbl->Count(); ++n )
		if( 0 != ( pSectNd = (*pSectionFmtTbl)[ n ]->GetSectionNode( sal_False ) )&&
			 TOX_CONTENT_SECTION == (pSect = &pSectNd->GetSection())->GetType())
		{
            const String& rNm = pSect->GetSectionName();
			if( rNm.Match( aName ) == nNmLen )
			{
				// Nummer bestimmen und das Flag setzen
				nNum = (sal_uInt16)rNm.Copy( nNmLen ).ToInt32();
				if( nNum-- && nNum < pSectionFmtTbl->Count() )
					pSetFlags[ nNum / 8 ] |= (0x01 << ( nNum & 0x07 ));
			}
			if( pChkStr && pChkStr->Equals( rNm ) )
				pChkStr = 0;
		}

	if( !pChkStr )
	{
		// alle Nummern entsprechend geflag, also bestimme die richtige Nummer
		nNum = pSectionFmtTbl->Count();
		for( n = 0; n < nFlagSize; ++n )
			if( 0xff != ( nTmp = pSetFlags[ n ] ))
			{
				// also die Nummer bestimmen
				nNum = n * 8;
				while( nTmp & 1 )
					++nNum, nTmp >>= 1;
				break;
			}
	}
	delete [] pSetFlags;
	if( pChkStr )
		return *pChkStr;
	ASSERT( rTOXBase.ISA( SwTOXBaseSection ),
					"keine TOXBaseSection!" );
	SwTOXBaseSection* pTOX = (SwTOXBaseSection*)&rTOXBase;

	return bRet;
}




/*--------------------------------------------------------------------
	 Beschreibung: Verzeichnis-Klasse
 --------------------------------------------------------------------*/

SwTOXBaseSection::SwTOXBaseSection(SwTOXBase const& rBase, SwSectionFmt & rFmt)
    : SwTOXBase( rBase )
    , SwSection( TOX_CONTENT_SECTION, aEmptyStr, rFmt )
{
	SetProtect( rBase.IsProtected() );
    SetSectionName( GetTOXName() );
}


SwTOXBaseSection::~SwTOXBaseSection()
{
    aSortArr.DeleteAndDestroy( 0, aSortArr.Count() );  // i120680
}


sal_Bool SwTOXBaseSection::SetPosAtStartEnd( SwPosition& rPos, sal_Bool bAtStart ) const
{
	sal_Bool bRet = sal_False;
	const SwSectionNode* pSectNd = GetFmt()->GetSectionNode();
	if( pSectNd )
	{
		SwCntntNode* pCNd;
		xub_StrLen nC = 0;
		if( bAtStart )
		{
			rPos.nNode = *pSectNd;
			pCNd = pSectNd->GetDoc()->GetNodes().GoNext( &rPos.nNode );
		}
		else
		{
			rPos.nNode = *pSectNd->EndOfSectionNode();
			pCNd = pSectNd->GetDoc()->GetNodes().GoPrevious( &rPos.nNode );
			if( pCNd ) nC = pCNd->Len();
    const SwSectionNode* pSectNd;
    if( !SwTOXBase::GetRegisteredIn()->GetDepends() ||
        !GetFmt() || 0 == (pSectNd = GetFmt()->GetSectionNode() ) ||
        !pSectNd->GetNodes().IsDocNodes() ||
        IsHiddenFlag() )
    {
        return;
    }

    if ( !mbKeepExpression )
    {
        maMSTOCExpression = String();
    }

    SwDoc* pDoc = (SwDoc*)pSectNd->GetDoc();

    DBG_ASSERT(pDoc != NULL, "Where is the document?");

    if(pAttr && pDoc && GetFmt())
        pDoc->ChgFmt(*GetFmt(), *pAttr);

    // OD 18.03.2003 #106329# - determine default page description, which
    // will be used by the content nodes, if no approriate one is found.
    const SwPageDesc* pDefaultPageDesc;
    {
        pDefaultPageDesc =
            pSectNd->GetSection().GetFmt()->GetPageDesc().GetPageDesc();
        if ( !_bNewTOX && !pDefaultPageDesc )
        {
            // determine page description of table-of-content
            sal_uInt32 nPgDescNdIdx = pSectNd->GetIndex() + 1;
            sal_uInt32* pPgDescNdIdx = &nPgDescNdIdx;
            pDefaultPageDesc = pSectNd->FindPageDesc( sal_False, pPgDescNdIdx );
            if ( nPgDescNdIdx < pSectNd->GetIndex() )
            {
                pDefaultPageDesc = 0;
            }
        }
        // OD 28.04.2003 #109166# - consider end node of content section in the
        // node array.
        if ( !pDefaultPageDesc &&
             ( pSectNd->EndOfSectionNode()->GetIndex() <
                 (pSectNd->GetNodes().GetEndOfContent().GetIndex() - 1) )
           )
        {
            // determine page description of content after table-of-content
            SwNodeIndex aIdx( *(pSectNd->EndOfSectionNode()) );
            const SwCntntNode* pNdAfterTOX = pSectNd->GetNodes().GoNext( &aIdx );
            const SwAttrSet& aNdAttrSet = pNdAfterTOX->GetSwAttrSet();
            const SvxBreak eBreak = aNdAttrSet.GetBreak().GetBreak();
        }
        if ( !pDefaultPageDesc )
        {
            // determine default page description
            pDefaultPageDesc =
                &const_cast<const SwDoc *>(pDoc)->GetPageDesc( 0 );
        }
    }

    pDoc->SetModified();

	// get current Language
    SwTOXInternational aIntl(  GetLanguage(),
                               TOX_INDEX == GetTOXType()->GetType() ?
                               GetOptions() : 0,
                               GetSortAlgorithm() );

	aSortArr.DeleteAndDestroy( 0, aSortArr.Count() );

	// find the first layout node for this TOX, if it only find the content
	// in his own chapter
	const SwTxtNode* pOwnChapterNode = IsFromChapter()
			? ::lcl_FindChapterNode( *pSectNd, 0 )
			: 0;


	//
	// insert title of TOX
	if( GetTitle().Len() )
	{
		// then insert the headline section
		SwNodeIndex aIdx( *pSectNd, +1 );

		SwTxtNode* pHeadNd = pDoc->GetNodes().MakeTxtNode( aIdx,
								GetTxtFmtColl( FORM_TITLE ) );
        pHeadNd->InsertText( GetTitle(), SwIndex( pHeadNd ) );

		String sNm( GetTOXName() );
// ??Resource
sNm.AppendAscii( RTL_CONSTASCII_STRINGPARAM( "_Head" ));

        SwSectionData headerData( TOX_HEADER_SECTION, sNm );

		SwNodeIndex aStt( *pHeadNd ); aIdx--;
		SwSectionFmt* pSectFmt = pDoc->MakeSectionFmt( 0 );
        pDoc->GetNodes().InsertTextSection(
                aStt, *pSectFmt, headerData, 0, &aIdx, true, false);
	}

	// jetzt waere ein prima Zeitpunkt, um die Numerierung zu updaten
	pDoc->UpdateNumRule();

    if( GetCreateType() & nsSwTOXElement::TOX_MARK )
		UpdateMarks( aIntl, pOwnChapterNode );

    if( GetCreateType() & nsSwTOXElement::TOX_OUTLINELEVEL )
		UpdateOutline( pOwnChapterNode );

    if( GetCreateType() & nsSwTOXElement::TOX_TEMPLATE )
		UpdateTemplate( pOwnChapterNode );

    if( GetCreateType() & nsSwTOXElement::TOX_OLE ||
			TOX_OBJECTS == SwTOXBase::GetType())
        UpdateCntnt( nsSwTOXElement::TOX_OLE, pOwnChapterNode );


	SwNodeIndex aInsPos( *pFirstEmptyNd, 1 );
	for( nCnt = 0; nCnt < aSortArr.Count(); ++nCnt )
	{
		::SetProgressState( 0, pDoc->GetDocShell() );

		// setze den Text in das Verzeichniss
		sal_uInt16 nLvl = aSortArr[ nCnt ]->GetLevel();
		SwTxtFmtColl* pColl = (SwTxtFmtColl*)aCollArr[ nLvl ];
		if( !pColl )
		{
			pColl = GetTxtFmtColl( nLvl );
			aCollArr.Remove( nLvl );
			p = pColl;
			aCollArr.Insert( p , nLvl );
		}

		// Generierung: dynamische TabStops setzen
		SwTxtNode* pTOXNd = pDoc->GetNodes().MakeTxtNode( aInsPos , pColl );
		aSortArr[ nCnt ]->pTOXNd = pTOXNd;

		// Generierung: Form auswerten und Platzhalter
		//				fuer die Seitennummer eintragen
		//if it is a TOX_INDEX and the SwForm IsCommaSeparated()
		// then a range of entries must be generated into one paragraph
		sal_uInt16 nRange = 1;
		if(TOX_INDEX == SwTOXBase::GetType() &&
				GetTOXForm().IsCommaSeparated() &&
				aSortArr[nCnt]->GetType() == TOX_SORT_INDEX)
		{
			const SwTOXMark& rMark = aSortArr[nCnt]->pTxtMark->GetTOXMark();
			const String sPrimKey = rMark.GetPrimaryKey();
			const String sSecKey = rMark.GetSecondaryKey();
			const SwTOXMark* pNextMark = 0;
			while(aSortArr.Count() > (nCnt + nRange)&&
					aSortArr[nCnt + nRange]->GetType() == TOX_SORT_INDEX &&
					0 != (pNextMark = &(aSortArr[nCnt + nRange]->pTxtMark->GetTOXMark())) &&
					pNextMark->GetPrimaryKey() == sPrimKey &&
					pNextMark->GetSecondaryKey() == sSecKey)
				nRange++;
		}
        // OD 18.03.2003 #106329# - pass node index of table-of-content section
        // and default page description to method <GenerateText(..)>.
        GenerateText( nCnt, nRange, aStrArr, pSectNd->GetIndex(), pDefaultPageDesc );
		nCnt += nRange - 1;
	}

	// delete the first dummy node and remove all Cursor into the prev node
	aInsPos = *pFirstEmptyNd;
	{
		SwPaM aCorPam( *pFirstEmptyNd );
		aCorPam.GetPoint()->nContent.Assign( pFirstEmptyNd, 0 );
		if( !aCorPam.Move( fnMoveForward ) )
			aCorPam.Move( fnMoveBackward );
		SwNodeIndex aEndIdx( aInsPos, 1 );
		pDoc->CorrAbs( aInsPos, aEndIdx, *aCorPam.GetPoint(), sal_True );

		// Task 70995 - save and restore PageDesc and Break Attributes
        if( pFirstEmptyNd->HasSwAttrSet() )
		{
			if( GetTitle().Len() )
				aEndIdx = *pSectNd;
			else
				aEndIdx = *pFirstEmptyNd;
			SwCntntNode* pCNd = pDoc->GetNodes().GoNext( &aEndIdx );
            if( pCNd ) // Robust against defect documents, e.g. i60336
                pCNd->SetAttr( *pFirstEmptyNd->GetpSwAttrSet() );
		}
	}

	// now create the new Frames
	sal_uLong nIdx = pSectNd->GetIndex();
	// don't delete if index is empty
	if(nIdx + 2 < pSectNd->EndOfSectionIndex())
		pDoc->GetNodes().Delete( aInsPos, 1 );

	aN2L.RestoreUpperFrms( pDoc->GetNodes(), nIdx, nIdx + 1 );
	std::set<SwRootFrm*> aAllLayouts = pDoc->GetAllLayouts();
	for ( std::set<SwRootFrm*>::iterator pLayoutIter = aAllLayouts.begin(); pLayoutIter != aAllLayouts.end(); pLayoutIter++)
	{
		SwFrm::CheckPageDescs( (SwPageFrm*)(*pLayoutIter)->Lower() );
	}//swmod 080310

	SetProtect( SwTOXBase::IsProtected() );
}

/*--------------------------------------------------------------------
	 Beschreibung: Template  auswerten
 --------------------------------------------------------------------*/



/*--------------------------------------------------------------------
	 Beschreibung: Aus Markierungen erzeugen
 --------------------------------------------------------------------*/

void SwTOXBaseSection::UpdateMarks( const SwTOXInternational& rIntl,
									const SwTxtNode* pOwnChapterNode )
{
	const SwTOXType* pType = (SwTOXType*) SwTOXBase::GetRegisteredIn();
	if( !pType->GetDepends() )
		return;

	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	TOXTypes eTOXTyp = GetTOXType()->GetType();
	SwIterator<SwTOXMark,SwTOXType> aIter( *pType );

	SwTxtTOXMark* pTxtMark;
	SwTOXMark* pMark;
	for( pMark = aIter.First(); pMark; pMark = aIter.Next() )
	{
		::SetProgressState( 0, pDoc->GetDocShell() );

		if( pMark->GetTOXType()->GetType() == eTOXTyp &&
			0 != ( pTxtMark = pMark->GetTxtTOXMark() ) )
		{
			const SwTxtNode* pTOXSrc = pTxtMark->GetpTxtNd();
		}
	}
}


/*--------------------------------------------------------------------
	 Beschreibung:	Verzeichnisinhalt aus Gliederungsebene generieren
 --------------------------------------------------------------------*/


void SwTOXBaseSection::UpdateOutline( const SwTxtNode* pOwnChapterNode )
{
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	SwNodes& rNds = pDoc->GetNodes();

	const SwOutlineNodes& rOutlNds = rNds.GetOutLineNds();
	for( sal_uInt16 n = 0; n < rOutlNds.Count(); ++n )
	{
		::SetProgressState( 0, pDoc->GetDocShell() );
		SwTxtNode* pTxtNd = rOutlNds[ n ]->GetTxtNode();
		if( pTxtNd && pTxtNd->Len() && pTxtNd->GetDepends() &&
			//sal_uInt16(pTxtNd->GetTxtColl()->GetOutlineLevel()+1) <= GetLevel() &&	//#outline level,zhaojianwei
			sal_uInt16( pTxtNd->GetAttrOutlineLevel()) <= GetLevel() &&	//<-end,zhaojianwei
			pTxtNd->getLayoutFrm( pDoc->GetCurrentLayout() ) &&
           !pTxtNd->HasHiddenParaField() &&
           !pTxtNd->HasHiddenCharAttribute( true ) &&
            ( !IsFromChapter() ||
			   ::lcl_FindChapterNode( *pTxtNd, 0 ) == pOwnChapterNode ))
		{
            SwTOXPara * pNew = new SwTOXPara( *pTxtNd, nsSwTOXElement::TOX_OUTLINELEVEL );
			InsertSorted( pNew );
		}
	}
}

/*--------------------------------------------------------------------
	 Beschreibung: Verzeichnisinhalt aus Vorlagenbereichen generieren
 --------------------------------------------------------------------*/

void SwTOXBaseSection::UpdateTemplate( const SwTxtNode* pOwnChapterNode )
{
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	for(sal_uInt16 i = 0; i < MAXLEVEL; i++)
	{
		String sTmpStyleNames = GetStyleNames(i);
		sal_uInt16 nTokenCount = sTmpStyleNames.GetTokenCount(TOX_STYLE_DELIMITER);
		for( sal_uInt16 nStyle = 0; nStyle < nTokenCount; ++nStyle )
		{
			SwTxtFmtColl* pColl = pDoc->FindTxtFmtCollByName(
									sTmpStyleNames.GetToken( nStyle,
													TOX_STYLE_DELIMITER ));
			//TODO: no outline Collections in content indexes if OutlineLevels are already included
			if( !pColl ||
				( TOX_CONTENT == SwTOXBase::GetType() &&
                  GetCreateType() & nsSwTOXElement::TOX_OUTLINELEVEL &&
				  //NO_NUMBERING != pColl->GetOutlineLevel() ) )//#outline level,zhaojianwei
					pColl->IsAssignedToListLevelOfOutlineStyle()) )//<-end,zhaojianwei
				  continue;

			SwIterator<SwTxtNode,SwFmtColl> aIter( *pColl );
			for( SwTxtNode* pTxtNd = aIter.First(); pTxtNd; pTxtNd = aIter.Next() )
			{
				::SetProgressState( 0, pDoc->GetDocShell() );

				if( pTxtNd->GetTxt().Len() && pTxtNd->getLayoutFrm( pDoc->GetCurrentLayout() ) &&
					pTxtNd->GetNodes().IsDocNodes() &&
					( !IsFromChapter() || pOwnChapterNode ==
						::lcl_FindChapterNode( *pTxtNd, 0 ) ) )
				{
                    SwTOXPara * pNew = new SwTOXPara( *pTxtNd, nsSwTOXElement::TOX_TEMPLATE, i + 1 );
					InsertSorted(pNew);
				}
			}
		}
	}
}

/* -----------------14.07.99 09:59-------------------
	Description: generate content from sequence fields
 --------------------------------------------------*/
void SwTOXBaseSection::UpdateSequence( const SwTxtNode* pOwnChapterNode )
{
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	SwFieldType* pSeqFld = pDoc->GetFldType(RES_SETEXPFLD, GetSequenceName(), false);
	if(!pSeqFld)
		return;

	SwIterator<SwFmtFld,SwFieldType> aIter( *pSeqFld );
	for( SwFmtFld* pFmtFld = aIter.First(); pFmtFld; pFmtFld = aIter.Next() )
	{
		const SwTxtFld* pTxtFld = pFmtFld->GetTxtFld();
		if(!pTxtFld)
			continue;
		const SwTxtNode& rTxtNode = pTxtFld->GetTxtNode();
		::SetProgressState( 0, pDoc->GetDocShell() );

		if( rTxtNode.GetTxt().Len() && rTxtNode.getLayoutFrm( pDoc->GetCurrentLayout() ) &&
			rTxtNode.GetNodes().IsDocNodes() &&
			( !IsFromChapter() ||
				::lcl_FindChapterNode( rTxtNode, 0 ) == pOwnChapterNode ) )
		{
            SwTOXPara * pNew = new SwTOXPara( rTxtNode, nsSwTOXElement::TOX_SEQUENCE, 1 );
			//set indexes if the number or the reference text are to be displayed
			if( GetCaptionDisplay() == CAPTION_TEXT )
			{
				pNew->SetStartIndex(
					SwGetExpField::GetReferenceTextPos( *pFmtFld, *pDoc ));
			}
			else if(GetCaptionDisplay() == CAPTION_NUMBER)
			{
				pNew->SetEndIndex(*pTxtFld->GetStart() + 1);
			}
			InsertSorted(pNew);
		}
	}
}

void SwTOXBaseSection::UpdateAuthorities( const SwTOXInternational& rIntl )
{
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	SwFieldType* pAuthFld = pDoc->GetFldType(RES_AUTHORITY, aEmptyStr, false);
	if(!pAuthFld)
		return;

	SwIterator<SwFmtFld,SwFieldType> aIter( *pAuthFld );
	for( SwFmtFld* pFmtFld = aIter.First(); pFmtFld; pFmtFld = aIter.Next() )
	{
		const SwTxtFld* pTxtFld = pFmtFld->GetTxtFld();
		//undo
		if(!pTxtFld)
			continue;
		const SwTxtNode& rTxtNode = pTxtFld->GetTxtNode();
		::SetProgressState( 0, pDoc->GetDocShell() );

//		const SwTxtNode* pChapterCompareNode = 0;

		if( rTxtNode.GetTxt().Len() && rTxtNode.getLayoutFrm( pDoc->GetCurrentLayout() ) &&
			rTxtNode.GetNodes().IsDocNodes() /*&&
			(!IsFromChapter() || pChapterCompareNode == pOwnChapterNode) */)
		{
            //#106485# the body node has to be used!
            SwCntntFrm *pFrm = rTxtNode.getLayoutFrm( pDoc->GetCurrentLayout() );
            SwPosition aFldPos(rTxtNode);
            const SwTxtNode* pTxtNode = 0;
            if(pFrm && !pFrm->IsInDocBody())
                pTxtNode = GetBodyTxtNode( *pDoc, aFldPos, *pFrm );
            if(!pTxtNode)
                pTxtNode = &rTxtNode;
            SwTOXAuthority* pNew = new SwTOXAuthority( *pTxtNode, *pFmtFld, rIntl );

			InsertSorted(pNew);
		}
	}
}


void SwTOXBaseSection::UpdateCntnt( SwTOXElement eMyType,
									const SwTxtNode* pOwnChapterNode )
{
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	SwNodes& rNds = pDoc->GetNodes();
	// auf den 1. Node der 1. Section
	sal_uLong nIdx = rNds.GetEndOfAutotext().StartOfSectionIndex() + 2,
		 nEndIdx = rNds.GetEndOfAutotext().GetIndex();

	while( nIdx < nEndIdx )
	{
		::SetProgressState( 0, pDoc->GetDocShell() );

		SwNode* pNd = rNds[ nIdx ];
		SwCntntNode* pCNd = 0;

		if( pCNd )
		{
			//find node in body text
            int nSetLevel = USHRT_MAX;

            //#111105# tables of tables|illustrations|objects don't support hierarchies
            if( IsLevelFromChapter() &&
                    TOX_TABLES != SwTOXBase::GetType() &&
                    TOX_ILLUSTRATIONS != SwTOXBase::GetType() &&
                    TOX_OBJECTS != SwTOXBase::GetType() )
            {
                const SwTxtNode* pOutlNd = ::lcl_FindChapterNode( *pCNd,
                    MAXLEVEL - 1 );
                if ( pOutlNd )
                {
                    if ( pOutlNd->GetTxtColl()->IsAssignedToListLevelOfOutlineStyle() )
                    {
                        nSetLevel = pOutlNd->GetTxtColl()->GetAttrOutlineLevel();
                    }
                }
            }

            if ( pCNd->getLayoutFrm( pDoc->GetCurrentLayout() ) && ( !IsFromChapter() ||
                                                                     ::lcl_FindChapterNode( *pCNd, 0 ) == pOwnChapterNode ) )
            {
                SwTOXPara * pNew =
                    new SwTOXPara(
                        *pCNd,
                        eMyType,
                        ( USHRT_MAX != nSetLevel ) ? static_cast< sal_uInt16 >( nSetLevel ) : FORM_ALPHA_DELIMITTER );
                InsertSorted( pNew );
            }
        }

        nIdx = pNd->StartOfSectionNode()->EndOfSectionIndex() + 2;  // 2 == End-/StartNode
    }
}

/*--------------------------------------------------------------------
	 Beschreibung:	Tabelleneintraege zusammensuchen
 --------------------------------------------------------------------*/

void SwTOXBaseSection::UpdateTable( const SwTxtNode* pOwnChapterNode )
{
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	SwNodes& rNds = pDoc->GetNodes();
	const SwFrmFmts& rArr = *pDoc->GetTblFrmFmts();

	for( sal_uInt16 n = 0; n < rArr.Count(); ++n )
	{
		::SetProgressState( 0, pDoc->GetDocShell() );

		SwTable* pTmpTbl = SwTable::FindTable( rArr[ n ] );
		SwTableBox* pFBox;
		if( pTmpTbl && 0 != (pFBox = pTmpTbl->GetTabSortBoxes()[0] ) &&
			pFBox->GetSttNd() && pFBox->GetSttNd()->GetNodes().IsDocNodes() )
		{
			const SwTableNode* pTblNd = pFBox->GetSttNd()->FindTableNode();
			SwNodeIndex aCntntIdx( *pTblNd, 1 );

            SwCntntNode* pCNd;
            while (0 != ( pCNd = rNds.GoNext( &aCntntIdx ) ) &&
                   aCntntIdx.GetIndex() < pTblNd->EndOfSectionIndex())
            {
                if ( pCNd->getLayoutFrm( pDoc->GetCurrentLayout() )
                     && ( !IsFromChapter()
                          || ::lcl_FindChapterNode( *pCNd, 0 ) == pOwnChapterNode ) )
                {
                    SwTOXTable * pNew = new SwTOXTable( *pCNd );
                    if ( IsLevelFromChapter() && TOX_TABLES != SwTOXBase::GetType() )
                    {
                        const SwTxtNode* pOutlNd = ::lcl_FindChapterNode( *pCNd, MAXLEVEL - 1 );
                        if ( pOutlNd )
                        {
                            if ( pOutlNd->GetTxtColl()->IsAssignedToListLevelOfOutlineStyle() )
                            {
                                const int nTmp = pOutlNd->GetTxtColl()->GetAttrOutlineLevel();
                                pNew->SetLevel( static_cast< sal_uInt16 >( nTmp ) );
                            }
                        }
                    }
                    InsertSorted( pNew );
                    break;
                }
            }
        }
    }
}

/*--------------------------------------------------------------------
	 Beschreibung:	String generieren anhand der Form
					SonderZeichen 0-31 und 255 entfernen
 --------------------------------------------------------------------*/


// OD 18.03.2003 #106329# - add parameter <_TOXSectNdIdx> and <_pDefaultPageDesc>
// in order to control, which page description is used, no appropriate one is found.
void SwTOXBaseSection::GenerateText( sal_uInt16 nArrayIdx,
                                     sal_uInt16 nCount,
                                     SvStringsDtor& ,
                                     const sal_uInt32   _nTOXSectNdIdx,
                                     const SwPageDesc*  _pDefaultPageDesc )
{
	LinkStructArr	aLinkArr;
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();
	::SetProgressState( 0, pDoc->GetDocShell() );

	//pTOXNd is only set at the first mark
	SwTxtNode* pTOXNd = (SwTxtNode*)aSortArr[nArrayIdx]->pTOXNd;
	String& rTxt = (String&)pTOXNd->GetTxt();
	rTxt.Erase();
	for(sal_uInt16 nIndex = nArrayIdx; nIndex < nArrayIdx + nCount; nIndex++)
	{
		if(nIndex > nArrayIdx)
			rTxt.AppendAscii( RTL_CONSTASCII_STRINGPARAM( ", " )); // comma separation
		// String mit dem Pattern aus der Form initialisieren
		const SwTOXSortTabBase& rBase = *aSortArr[nIndex];
		sal_uInt16 nLvl = rBase.GetLevel();
		ASSERT( nLvl < GetTOXForm().GetFormMax(), "ungueltiges FORM_LEVEL");

        SvxTabStopItem aTStops( 0, 0, SVX_TAB_ADJUST_DEFAULT, RES_PARATR_TABSTOP );
		xub_StrLen nLinkStartPosition = STRING_NOTFOUND;
        String  sLinkCharacterStyle; //default to "Default" character style - which is none
		String sURL;
		// create an enumerator
        // #i21237#
        SwFormTokens aPattern = GetTOXForm().GetPattern(nLvl);
        SwFormTokens::iterator aIt = aPattern.begin();
		// remove text from node
		while(aIt != aPattern.end()) // #i21237#
		{
			SwFormToken aToken = *aIt; // #i21237#
			xub_StrLen nStartCharStyle = rTxt.Len();
			switch( aToken.eTokenType )
			{
			case TOKEN_ENTRY_NO:
				// fuer Inhaltsverzeichnis Numerierung
                rTxt.Insert( lcl_GetNumString( rBase, aToken.nChapterFormat == CF_NUMBER, static_cast<sal_uInt8>(aToken.nOutlineLevel - 1)) );
				break;

			case TOKEN_ENTRY_TEXT:
				{
					SwIndex aIdx( pTOXNd, rTxt.Len() );
					rBase.FillText( *pTOXNd, aIdx );
				}
				break;

			case TOKEN_ENTRY:
				{
					// fuer Inhaltsverzeichnis Numerierung
					rTxt.Insert( lcl_GetNumString( rBase, sal_True, MAXLEVEL ));

					SwIndex aIdx( pTOXNd, rTxt.Len() );
					rBase.FillText( *pTOXNd, aIdx );
				}
				break;

			case TOKEN_TAB_STOP:
                if (aToken.bWithTab) // #i21237#
                    rTxt.Append('\t');
				//

				if(SVX_TAB_ADJUST_END > aToken.eTabAlign)
				{
					const SvxLRSpaceItem& rLR =
                        (SvxLRSpaceItem&)pTOXNd->
                        SwCntntNode::GetAttr( RES_LR_SPACE, sal_True );

					long nTabPosition = aToken.nTabStopPosition;
					if( !GetTOXForm().IsRelTabPos() && rLR.GetTxtLeft() )
						nTabPosition -= rLR.GetTxtLeft();
					aTStops.Insert( SvxTabStop( nTabPosition,
                                                aToken.eTabAlign,
												cDfltDecimalChar,
												aToken.cTabFillChar ));
				}
				else
				{
					const SwPageDesc* pPageDesc = ((SwFmtPageDesc&)pTOXNd->
								SwCntntNode::GetAttr( RES_PAGEDESC )).GetPageDesc();

					sal_Bool bCallFindRect = sal_True;
					long nRightMargin;
					if( pPageDesc )
					{
						const SwFrm* pFrm = pTOXNd->getLayoutFrm( pDoc->GetCurrentLayout(), 0, 0, sal_True );
						if( !pFrm || 0 == ( pFrm = pFrm->FindPageFrm() ) ||
							pPageDesc != ((SwPageFrm*)pFrm)->GetPageDesc() )
							// dann muss man ueber den PageDesc gehen
							bCallFindRect = sal_False;
					}

					SwRect aNdRect;
					if( bCallFindRect )
						aNdRect = pTOXNd->FindLayoutRect( sal_True );

					if( aNdRect.IsEmpty() )
					{

						const SwFrmFmt& rPgDscFmt = pPageDesc->GetMaster();
						nRightMargin = rPgDscFmt.GetFrmSize().GetWidth() -
								 		rPgDscFmt.GetLRSpace().GetLeft() -
								 		rPgDscFmt.GetLRSpace().GetRight();
					}
					else
						nRightMargin = aNdRect.Width();
                    //#i24363# tab stops relative to indent
                    if( pDoc->get(IDocumentSettingAccess::TABS_RELATIVE_TO_INDENT) )
                    {
                        //left margin of paragraph style
                        const SvxLRSpaceItem& rLRSpace = pTOXNd->GetTxtColl()->GetLRSpace();
                        nRightMargin -= rLRSpace.GetLeft();
                        nRightMargin -= rLRSpace.GetTxtFirstLineOfst();
					// ein bischen trickreich: suche irgend einen Frame
					const SwTOXSource* pTOXSource = 0;
					if(rBase.aTOXSources.Count())
						pTOXSource = &rBase.aTOXSources[0];

                    // --> OD 2008-02-14 #i53420#
//                    if( pTOXSource && pTOXSource->pNd
//                        pTOXSource->pNd->IsTxtNode() )
                    if ( pTOXSource && pTOXSource->pNd &&
                         pTOXSource->pNd->IsCntntNode() )
                    // <--
					{
						const SwCntntFrm* pFrm = pTOXSource->pNd->getLayoutFrm( pDoc->GetCurrentLayout() );
						if( pFrm )
						{
							SwChapterFieldType aFldTyp;
							SwChapterField aFld( &aFldTyp, aToken.nChapterFormat );
                            aFld.SetLevel( static_cast<sal_uInt8>(aToken.nOutlineLevel - 1) );
                            // --> OD 2008-02-14 #i53420#
//                            aFld.ChangeExpansion( pFrm, (SwTxtNode*)pTOXSource->pNd, sal_True );
                            aFld.ChangeExpansion( pFrm,
                                dynamic_cast<const SwCntntNode*>(pTOXSource->pNd),
                                sal_True );
                            // <--
                            //---> i89791
                            // OD 2008-06-26 - continue to support CF_NUMBER
                            // and CF_NUM_TITLE in order to handle ODF 1.0/1.1
                            // written by OOo 3.x in the same way as OOo 2.x
                            // would handle them.
                            if ( CF_NUM_NOPREPST_TITLE == aToken.nChapterFormat ||
                                 CF_NUMBER == aToken.nChapterFormat )
                                rTxt.Insert(aFld.GetNumber()); //get the string number without pre/postfix
                            else if ( CF_NUMBER_NOPREPST == aToken.nChapterFormat ||
                                      CF_NUM_TITLE == aToken.nChapterFormat )
                            //<---
							{
								rTxt += aFld.GetNumber();
								rTxt += ' ';
								rTxt += aFld.GetTitle();
							}
							else if(CF_TITLE == aToken.nChapterFormat)
								rTxt += aFld.GetTitle();
						}
					}
				}
				break;

			case TOKEN_LINK_START:
				nLinkStartPosition = rTxt.Len();
                sLinkCharacterStyle = aToken.sCharStyleName;
            break;

			case TOKEN_LINK_END:
					//TODO: only paired start/end tokens are valid
				if( STRING_NOTFOUND != nLinkStartPosition)
				{
					SwIndex aIdx( pTOXNd, nLinkStartPosition );
					//pTOXNd->Erase( aIdx, SwForm::nFormLinkSttLen );
					xub_StrLen nEnd = rTxt.Len();

					if( !sURL.Len() )
					{
						sURL = rBase.GetURL();
						if( !sURL.Len() )
							break;
					}
                    LinkStruct* pNewLink = new LinkStruct(sURL, nLinkStartPosition,
                                                    nEnd);
                    const sal_uInt16 nPoolId =
                            sLinkCharacterStyle.Len() == 0
                            ? USHRT_MAX
                            : SwStyleNameMapper::GetPoolIdFromUIName( sLinkCharacterStyle, nsSwGetPoolIdFromName::GET_POOLID_CHRFMT );
                    pNewLink->aINetFmt.SetVisitedFmtAndId( sLinkCharacterStyle, nPoolId );
                    pNewLink->aINetFmt.SetINetFmtAndId( sLinkCharacterStyle, nPoolId );
                    aLinkArr.Insert( pNewLink, aLinkArr.Count() );
					nLinkStartPosition = STRING_NOTFOUND;
                    sLinkCharacterStyle.Erase();
				}
				break;

			case TOKEN_AUTHORITY:
				{
					ToxAuthorityField eField = (ToxAuthorityField)aToken.nAuthorityField;
					SwIndex aIdx( pTOXNd, rTxt.Len() );
					rBase.FillText( *pTOXNd, aIdx, static_cast<sal_uInt16>(eField) );
				}
				break;
            case TOKEN_END: break;
			}

			if( aToken.sCharStyleName.Len() )
			{
				SwCharFmt* pCharFmt;
				if(	USHRT_MAX != aToken.nPoolId )
					pCharFmt = pDoc->GetCharFmtFromPool( aToken.nPoolId );
				else
					pCharFmt = pDoc->FindCharFmtByName( aToken.sCharStyleName);

                if (pCharFmt)
                {
                    SwFmtCharFmt aFmt( pCharFmt );
                    pTOXNd->InsertItem( aFmt, nStartCharStyle,
                        rTxt.Len(), nsSetAttrMode::SETATTR_DONTEXPAND );
                }
            }

            aIt++; // #i21237#
		}

        pTOXNd->SetAttr( aTStops );
	}

	if(aLinkArr.Count())
		for(sal_uInt16 i = 0; i < aLinkArr.Count(); ++i )
		{
			LinkStruct* pTmp = aLinkArr.GetObject(i);
            pTOXNd->InsertItem( pTmp->aINetFmt, pTmp->nStartTextPos,
							pTmp->nEndTextPos);
		}
}

/*--------------------------------------------------------------------
	 Beschreibung: Seitennummer errechnen und nach dem Formatieren
				   eintragen
 --------------------------------------------------------------------*/

void SwTOXBaseSection::UpdatePageNum()
{
	if( !aSortArr.Count() )
		return ;

	// die aktuellen Seitennummern ins Verzeichnis eintragen
	SwPageFrm*	pAktPage	= 0;
	sal_uInt16		nPage		= 0;
	SwDoc* pDoc = (SwDoc*)GetFmt()->GetDoc();

    SwTOXInternational aIntl( GetLanguage(),
                              TOX_INDEX == GetTOXType()->GetType() ?
                              GetOptions() : 0,
                              GetSortAlgorithm() );

	for( sal_uInt16 nCnt = 0; nCnt < aSortArr.Count(); ++nCnt )
	{
		// Schleife ueber alle SourceNodes
		SvUShorts aNums;		//Die Seitennummern
		SvPtrarr  aDescs;		//Die PageDescriptoren passend zu den Seitennummern.
		SvUShorts* pMainNums = 0; // contains page numbers of main entries

		// process run in lines
		sal_uInt16 nRange = 0;
		if(GetTOXForm().IsCommaSeparated() &&
				aSortArr[nCnt]->GetType() == TOX_SORT_INDEX)
		{
			const SwTOXMark& rMark = aSortArr[nCnt]->pTxtMark->GetTOXMark();
			const String sPrimKey = rMark.GetPrimaryKey();
			const String sSecKey = rMark.GetSecondaryKey();
			const SwTOXMark* pNextMark = 0;
			while(aSortArr.Count() > (nCnt + nRange)&&
					aSortArr[nCnt + nRange]->GetType() == TOX_SORT_INDEX &&
					0 != (pNextMark = &(aSortArr[nCnt + nRange]->pTxtMark->GetTOXMark())) &&
					pNextMark->GetPrimaryKey() == sPrimKey &&
					pNextMark->GetSecondaryKey() == sSecKey)
				nRange++;
		}
		else
			nRange = 1;

	}
	// nach dem Setzen der richtigen Seitennummer, das Mapping-Array
	// wieder loeschen !!
	aSortArr.DeleteAndDestroy( 0, aSortArr.Count() );
}


/*--------------------------------------------------------------------
	 Beschreibung: Austausch der Seitennummer-Platzhalter
 --------------------------------------------------------------------*/


void SwTOXBaseSection::_UpdatePageNum( SwTxtNode* pNd,
									const SvUShorts& rNums,
									const SvPtrarr & rDescs,
									const SvUShorts* pMainEntryNums,
									const SwTOXInternational& rIntl )
{
	//collect starts end ends of main entry character style
	SvUShorts* pCharStyleIdx = pMainEntryNums ? new SvUShorts : 0;

	String sSrchStr( cNumRepl );
	sSrchStr.AppendAscii( sPageDeli ) += cNumRepl;
	xub_StrLen nStartPos = pNd->GetTxt().Search( sSrchStr );
	( sSrchStr = cNumRepl ) += cEndPageNum;
	xub_StrLen nEndPos = pNd->GetTxt().Search( sSrchStr );
	sal_uInt16 i;

	if( STRING_NOTFOUND == nEndPos || !rNums.Count() )
		return;

	if( STRING_NOTFOUND == nStartPos || nStartPos > nEndPos)
		nStartPos = nEndPos;

	sal_uInt16 nOld = rNums[0],
		   nBeg = nOld,
		   nCount  = 0;
	String aNumStr( SvxNumberType( ((SwPageDesc*)rDescs[0])->GetNumType() ).
					GetNumStr( nBeg ) );
	if( pCharStyleIdx && lcl_HasMainEntry( pMainEntryNums, nBeg ))
	{
		sal_uInt16 nTemp = 0;
		pCharStyleIdx->Insert( nTemp, pCharStyleIdx->Count());
	}

	// Platzhalter loeschen
	SwIndex aPos(pNd, nStartPos);
	SwCharFmt* pPageNoCharFmt = 0;
	SwpHints* pHints = pNd->GetpSwpHints();
	if(pHints)
		for(sal_uInt16 nHintIdx = 0; nHintIdx < pHints->GetStartCount(); nHintIdx++)
		{
			SwTxtAttr* pAttr = pHints->GetStart(nHintIdx);
			const xub_StrLen nTmpEnd = pAttr->End() ? *pAttr->End() : 0;
			if(	nStartPos >= *pAttr->GetStart() &&
				(nStartPos + 2) <= nTmpEnd &&
				pAttr->Which() == RES_TXTATR_CHARFMT)
			{
				pPageNoCharFmt = pAttr->GetCharFmt().GetCharFmt();
				break;
			}
		}
    pNd->EraseText(aPos, nEndPos - nStartPos + 2);

	for( i = 1; i < rNums.Count(); ++i)
	{
		SvxNumberType aType( ((SwPageDesc*)rDescs[i])->GetNumType() );
		if( TOX_INDEX == SwTOXBase::GetType() )
		{	// Zusammenfassen f. ff.
			// Alle folgenden aufaddieren
			// break up if main entry starts or ends and
			// insert a char style index
			sal_Bool bMainEntryChanges = lcl_HasMainEntry(pMainEntryNums, nOld)
					!= lcl_HasMainEntry(pMainEntryNums, rNums[i]);

			if(nOld == rNums[i]-1 && !bMainEntryChanges &&
                0 != (GetOptions() & (nsSwTOIOptions::TOI_FF|nsSwTOIOptions::TOI_DASH)))
				nCount++;
			nOld = rNums[i];
		}
		else
		{	// Alle Nummern eintragen
			aNumStr += aType.GetNumStr( sal_uInt16(rNums[i]) );
			if(i != (rNums.Count()-1))
				aNumStr.AppendAscii( sPageDeli );
		}
	}
	// Bei Ende und ff. alten Wert flushen
	if( TOX_INDEX == SwTOXBase::GetType() )
	{
        if(GetOptions() & nsSwTOIOptions::TOI_FF)
		{
			if( nCount >= 1 )
				aNumStr += rIntl.GetFollowingText( nCount > 1 );
		}
		else
		{
			if(nCount >= 2)
				aNumStr +='-';
			else if(nCount == 1)
				aNumStr.AppendAscii( sPageDeli );
//#58127# Wenn nCount == 0, dann steht die einzige Seitenzahl schon im aNumStr!
			if(nCount)
				aNumStr += SvxNumberType( ((SwPageDesc*)rDescs[i-1])->
								GetNumType() ).GetNumStr( nBeg+nCount );
		}
	}
    pNd->InsertText( aNumStr, aPos,
           static_cast<IDocumentContentOperations::InsertFlags>(
               IDocumentContentOperations::INS_EMPTYEXPAND |
               IDocumentContentOperations::INS_FORCEHINTEXPAND) );
	if(pPageNoCharFmt)
	{
        SwFmtCharFmt aCharFmt( pPageNoCharFmt );
        pNd->InsertItem(aCharFmt, nStartPos, nStartPos + aNumStr.Len(), nsSetAttrMode::SETATTR_DONTEXPAND);
    }

	//now the main entries should get there character style
	if(pCharStyleIdx && pCharStyleIdx->Count() && GetMainEntryCharStyle().Len())
	{
		// eventually the last index must me appended
		if(pCharStyleIdx->Count()&0x01)
			pCharStyleIdx->Insert(aNumStr.Len(), pCharStyleIdx->Count());

		//search by name
		SwDoc* pDoc = pNd->GetDoc();
		sal_uInt16 nPoolId = SwStyleNameMapper::GetPoolIdFromUIName( GetMainEntryCharStyle(), nsSwGetPoolIdFromName::GET_POOLID_CHRFMT );
		SwCharFmt* pCharFmt = 0;
		if(USHRT_MAX != nPoolId)
			pCharFmt = pDoc->GetCharFmtFromPool(nPoolId);
		else
			pCharFmt = pDoc->FindCharFmtByName( GetMainEntryCharStyle() );
		if(!pCharFmt)
			pCharFmt = pDoc->MakeCharFmt(GetMainEntryCharStyle(), 0);

		//find the page numbers in aNumStr and set the character style
		xub_StrLen nOffset = pNd->GetTxt().Len() - aNumStr.Len();
		SwFmtCharFmt aCharFmt(pCharFmt);
		for(sal_uInt16 j = 0; j < pCharStyleIdx->Count(); j += 2)
		{
			xub_StrLen nStartIdx = (*pCharStyleIdx)[j] + nOffset;
			xub_StrLen nEndIdx = (*pCharStyleIdx)[j + 1]  + nOffset;
            pNd->InsertItem(aCharFmt, nStartIdx, nEndIdx, nsSetAttrMode::SETATTR_DONTEXPAND);
		}

	}
	delete pCharStyleIdx;
}


/*--------------------------------------------------------------------
	 Beschreibung: Sortiert einfuegen in das SortArr
 --------------------------------------------------------------------*/

void SwTOXBaseSection::InsertSorted(SwTOXSortTabBase* pNew)
{
	Range aRange(0, aSortArr.Count());
	if( TOX_INDEX == SwTOXBase::GetType() && pNew->pTxtMark )
	{
		const SwTOXMark& rMark = pNew->pTxtMark->GetTOXMark();
		// Schluessel auswerten
		// Den Bereich ermitteln, in dem einzufuegen ist
        if( 0 == (GetOptions() & nsSwTOIOptions::TOI_KEY_AS_ENTRY) &&
			rMark.GetPrimaryKey().Len() )
		{
            aRange = GetKeyRange( rMark.GetPrimaryKey(),
                                  rMark.GetPrimaryKeyReading(),
                                  *pNew, FORM_PRIMARY_KEY, aRange );

            if( rMark.GetSecondaryKey().Len() )
                aRange = GetKeyRange( rMark.GetSecondaryKey(),
                                      rMark.GetSecondaryKeyReading(),
                                      *pNew, FORM_SECONDARY_KEY, aRange );
		}
	}
	//search for identical entries and remove the trailing one
	if(TOX_AUTHORITIES == SwTOXBase::GetType())
	{
		for(short i = (short)aRange.Min(); i < (short)aRange.Max(); ++i)
		{
			SwTOXSortTabBase* pOld = aSortArr[i];
			if(*pOld == *pNew)
			{
				if(*pOld < *pNew)
				{
					delete pNew;
					return;
				}
				else
				{
					// remove the old content
					aSortArr.DeleteAndDestroy( i, 1 );
					aRange.Max()--;
					break;
				}
			}
		}
	}

	// find position and insert
	//
	short i;

	for( i = (short)aRange.Min(); i < (short)aRange.Max(); ++i)
	{	// nur auf gleicher Ebene pruefen
		//
		SwTOXSortTabBase* pOld = aSortArr[i];
		if(*pOld == *pNew)
		{
			if(TOX_AUTHORITIES != SwTOXBase::GetType())
			{
				// Eigener Eintrag fuer Doppelte oder Keywords
				//
				if( pOld->GetType() == TOX_SORT_CUSTOM &&
                    pNew->GetOptions() & nsSwTOIOptions::TOI_KEY_AS_ENTRY)
					continue;

                if(!(pNew->GetOptions() & nsSwTOIOptions::TOI_SAME_ENTRY))
				{	// Eigener Eintrag
					aSortArr.Insert(pNew, i );
					return;
				}
				// Eintrag schon vorhanden in Referenzliste aufnehmen
				pOld->aTOXSources.Insert( pNew->aTOXSources[0],
											pOld->aTOXSources.Count() );

				delete pNew;
				return;
			}
#ifdef DBG_UTIL
			else
				DBG_ERROR("Bibliography entries cannot be found here");
#endif
		}
		if(*pNew < *pOld)
			break;
	}
	// SubLevel Skippen
	while( TOX_INDEX == SwTOXBase::GetType() && i < aRange.Max() &&
		  aSortArr[i]->GetLevel() > pNew->GetLevel() )
		i++;

	// An Position i wird eingefuegt
	aSortArr.Insert(pNew, i );
}

/*--------------------------------------------------------------------
	 Beschreibung: Schluessel-Bereich suchen und evtl einfuegen
 --------------------------------------------------------------------*/

Range SwTOXBaseSection::GetKeyRange(const String& rStr, const String& rStrReading,
                                    const SwTOXSortTabBase& rNew,
                                    sal_uInt16 nLevel, const Range& rRange )
{
    const SwTOXInternational& rIntl = *rNew.pTOXIntl;
	String sToCompare(rStr);

	ASSERT(rRange.Min() >= 0 && rRange.Max() >= 0, "Min Max < 0");

	const sal_uInt16 nMin = (sal_uInt16)rRange.Min();
	const sal_uInt16 nMax = (sal_uInt16)rRange.Max();

    sal_uInt16 i;

	for( i = nMin; i < nMax; ++i)
	{
		SwTOXSortTabBase* pBase = aSortArr[i];

        String sMyString, sMyStringReading;
        pBase->GetTxt( sMyString, sMyStringReading );

        if( rIntl.IsEqual( sMyString, sMyStringReading, pBase->GetLocale(),
                           sToCompare, sToCompareReading, rNew.GetLocale() )  &&
                    pBase->GetLevel() == nLevel )
			break;
	}
	if(i == nMax)
	{	// Falls nicht vorhanden erzeugen und einfuegen
		//
        SwTOXCustom* pKey = new SwTOXCustom( sToCompare, sToCompareReading, nLevel, rIntl,
                                             rNew.GetLocale() );
		for(i = nMin; i < nMax; ++i)
		{
			if(nLevel == aSortArr[i]->GetLevel() &&  *pKey < *(aSortArr[i]))
				break;
		}
		aSortArr.Insert(pKey, i );
	}
	sal_uInt16 nStart = i+1;
	sal_uInt16 nEnd   = aSortArr.Count();

	// Ende des Bereiches suchen
	for(i = nStart; i < aSortArr.Count(); ++i)
	{
		if(aSortArr[i]->GetLevel() <= nLevel)
		{	nEnd = i;
			break;
		}
	}
	return Range(nStart, nEnd);
}


sal_Bool SwTOXBase::IsTOXBaseInReadonly() const
{
	const SwTOXBaseSection *pSect = PTR_CAST(SwTOXBaseSection, this);
	sal_Bool bRet = sal_False;
	const SwSectionNode* pSectNode;
	if(pSect && pSect->GetFmt() &&
			0 != (pSectNode = pSect->GetFmt()->GetSectionNode()))
	{
		const SwDocShell* pDocSh;
		bRet = (0 != (pDocSh = pSectNode->GetDoc()->GetDocShell()) &&
													pDocSh->IsReadOnly()) ||
            (0 != (pSectNode = pSectNode->StartOfSectionNode()->FindSectionNode())&&
					pSectNode->GetSection().IsProtectFlag());

	}
	return bRet;
}


void SwTOXBase::SetAttrSet( const SfxItemSet& rSet )
{
	SwTOXBaseSection *pSect = PTR_CAST(SwTOXBaseSection, this);
	if( pSect && pSect->GetFmt() )
        pSect->GetFmt()->SetFmtAttr( rSet );
}

sal_Bool SwTOXBase::GetInfo( SfxPoolItem& rInfo ) const
{
	return sal_True;
}
